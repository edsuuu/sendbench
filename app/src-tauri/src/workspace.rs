//! Coleções abertas nesta janela e as abertas antes.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use requisita_core::execute::Session;
use requisita_core::http::build_client;
use requisita_core::mock::MockHandle;
use requisita_core::model::{Collection, Execution, Settings, Variables};
use requisita_core::store::load_collection;
use tempfile::NamedTempFile;
use tokio::sync::oneshot;

use crate::commands::collection::OpenedCollection;

pub const CANCELLED: &str = "envio cancelado";

pub struct OpenCollection {
    pub root: PathBuf,
    /// Cookies e variáveis de execução duram enquanto a coleção está aberta.
    pub session: tokio::sync::Mutex<Session>,
    /// Os ajustes com que o cliente da sessão foi montado.
    client_settings: Mutex<Settings>,
    sending: Mutex<Sending>,
    mock: Mutex<Option<MockHandle>>,
}

/// O envio em curso e a resposta do último que terminou.
#[derive(Default)]
struct Sending {
    turn: u64,
    /// Largar esta ponta aborta o envio.
    cancel: Option<oneshot::Sender<()>>,
    response: Option<Savable>,
}

/// O que o botão de salvar pode gravar.
#[derive(Debug, Clone)]
pub enum Savable {
    Memory(Vec<u8>),
    File(PathBuf),
    /// A resposta não coube na memória e o corpo inteiro não foi guardado.
    Incomplete,
}

impl Savable {
    fn of(execution: &Execution) -> Option<Self> {
        let response = execution.response.as_ref()?;
        Some(match &response.body_file {
            Some(file) => Self::File(file.clone()),
            None if response.truncated => Self::Incomplete,
            None => Self::Memory(response.body.clone()),
        })
    }

    fn delete_file(&self) {
        if let Self::File(file) = self {
            delete(file);
        }
    }

    /// Grava ao lado e renomeia: se faltar disco no meio, o destino que já
    /// existia continua inteiro.
    ///
    /// # Errors
    /// Se o temporário sumiu ou o destino não aceita escrita.
    pub fn write_to(&self, destination: &Path) -> Result<(), String> {
        let failed = |error: io::Error| format!("não consegui salvar: {error}");
        let folder = destination.parent().unwrap_or(Path::new("."));
        let mut builder = tempfile::Builder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            // Sem isto o arquivo sairia legível só pelo dono. A umask ainda vale.
            builder.permissions(fs::Permissions::from_mode(0o666));
        }
        let mut file: NamedTempFile = builder.tempfile_in(folder).map_err(failed)?;
        match self {
            Self::Memory(body) => file.write_all(body).map_err(failed)?,
            Self::File(source) => {
                let mut source = fs::File::open(source).map_err(|error| {
                    format!("o arquivo da resposta sumiu, envie de novo: {error}")
                })?;
                io::copy(&mut source, &mut file).map_err(failed)?;
            }
            Self::Incomplete => return Err(INCOMPLETE.to_owned()),
        }
        file.persist(destination)
            .map_err(|error| failed(error.error))?;
        Ok(())
    }
}

const INCOMPLETE: &str = "o corpo inteiro desta resposta não foi guardado";

fn delete(file: &Path) {
    if let Err(error) = fs::remove_file(file)
        && error.kind() != io::ErrorKind::NotFound
    {
        eprintln!("[ERRO] o temporário da resposta não foi apagado: {error}");
    }
}

impl OpenCollection {
    fn sending(&self) -> MutexGuard<'_, Sending> {
        self.sending.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Aborta o envio anterior e apaga a resposta dele. O número devolvido vai
    /// para [`Self::finish_send`].
    pub fn start_send(&self) -> (u64, oneshot::Receiver<()>) {
        let (cancel, cancelled) = oneshot::channel();
        let mut sending = self.sending();
        sending.turn += 1;
        sending.cancel = Some(cancel);
        if let Some(previous) = sending.response.take() {
            previous.delete_file();
        }
        (sending.turn, cancelled)
    }

    /// # Errors
    /// Se o envio foi cancelado ou outro começou enquanto ele terminava.
    pub fn finish_send(&self, turn: u64, execution: Execution) -> Result<Execution, String> {
        let mut sending = self.sending();
        let response = Savable::of(&execution);
        if sending.turn != turn || sending.cancel.is_none() {
            if let Some(response) = response {
                response.delete_file();
            }
            return Err(CANCELLED.to_owned());
        }
        sending.response = response;
        Ok(execution)
    }

    pub fn cancel_send(&self) {
        self.sending().cancel = None;
    }

    /// Aborta o que houver, apaga a resposta guardada e desliga o mock.
    fn close(&self) {
        self.start_send();
        // Largar o mock o desliga.
        drop(self.swap_mock(None));
    }

    /// Guarda o mock ligado e devolve o anterior.
    pub fn swap_mock(&self, mock: Option<MockHandle>) -> Option<MockHandle> {
        let mut current = self.mock.lock().unwrap_or_else(PoisonError::into_inner);
        std::mem::replace(&mut current, mock)
    }

    /// # Errors
    /// Se não há resposta ou o corpo inteiro dela não foi guardado.
    pub fn savable(&self) -> Result<Savable, String> {
        match &self.sending().response {
            None => Err("não há resposta para salvar".to_owned()),
            Some(Savable::Incomplete) => Err(INCOMPLETE.to_owned()),
            Some(response) => Ok(response.clone()),
        }
    }

    /// A coleção como está no disco e a sessão de acordo com ela. A ordem importa:
    /// só quem tem a sessão lê, para não ler antes de o script anterior gravar.
    ///
    /// ponytail: relê a árvore inteira a cada envio; ler só a request e as pastas
    /// acima dela se a medida com 500 requests incomodar. E o cliente novo começa
    /// sem os cookies; guardar o pote fora dele se trocar de ajuste com a sessão
    /// aberta virar rotina.
    ///
    /// # Errors
    /// Se a coleção não abre ou o cliente não pode ser montado.
    pub async fn load(&self) -> Result<(Collection, tokio::sync::MutexGuard<'_, Session>), String> {
        let mut session = self.session.lock().await;
        let collection = load_collection(&self.root).map_err(|error| error.to_string())?;
        let settings = &collection.manifest.settings;
        session.forget_saved_environment();
        let mut built = self
            .client_settings
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let is_stale = built.verify_tls != settings.verify_tls
            || built.max_redirects != settings.max_redirects;
        if is_stale {
            session.client = build_client(settings).map_err(|error| error.to_string())?;
            built.clone_from(settings);
        }
        drop(built);
        Ok((collection, session))
    }
}

const MAX_RECENTS: usize = 10;

/// O `collection_id` que a tela usa é a posição nesta lista.
pub struct Workspace {
    collections: Mutex<Vec<Arc<OpenCollection>>>,
    recents_file: PathBuf,
    /// Da mais nova para a mais velha.
    recents: Mutex<Vec<String>>,
    /// Onde ficam os corpos grandes. Sem pasta, o excesso é descartado.
    spool_dir: Option<PathBuf>,
}

impl Workspace {
    /// Lista de recentes ausente ou estragada vira lista vazia.
    pub fn new(recents_file: PathBuf) -> Self {
        let saved = fs::read(&recents_file).unwrap_or_default();
        Self {
            collections: Mutex::default(),
            recents: Mutex::new(serde_json::from_slice(&saved).unwrap_or_default()),
            recents_file,
            spool_dir: None,
        }
    }

    pub fn with_spool_dir(mut self, folder: PathBuf) -> Self {
        self.spool_dir = Some(folder);
        self
    }

    /// Apaga os corpos guardados. Roda ao abrir o app e ao sair.
    ///
    /// ponytail: duas instâncias do app dividem a pasta; uma por processo se
    /// alguém usar assim.
    pub fn clear_spool(&self) {
        let Some(folder) = &self.spool_dir else {
            return;
        };
        let Ok(entries) = fs::read_dir(folder) else {
            return;
        };
        for entry in entries.flatten() {
            delete(&entry.path());
        }
    }

    pub fn spool_dir(&self) -> Option<PathBuf> {
        self.spool_dir.clone()
    }

    pub fn recents(&self) -> Vec<String> {
        let recents = self.recents.lock();
        recents.unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Falha ao gravar a lista não impede de usar a coleção.
    pub fn remember(&self, root: &Path) {
        let Some(path) = root.to_str() else {
            return;
        };
        let mut recents = self.recents.lock().unwrap_or_else(PoisonError::into_inner);
        recents.retain(|known| known != path);
        recents.insert(0, path.to_owned());
        recents.truncate(MAX_RECENTS);
        if let Err(error) = self.save_recents(&recents) {
            eprintln!("[ERRO] a lista de recentes não foi gravada: {error}");
        }
    }

    fn save_recents(&self, recents: &[String]) -> io::Result<()> {
        if let Some(folder) = self.recents_file.parent() {
            fs::create_dir_all(folder)?;
        }
        fs::write(&self.recents_file, serde_json::to_vec_pretty(recents)?)
    }

    /// Encerra envio, execução e mock das coleções abertas antes.
    ///
    /// # Errors
    /// Se a pasta não é uma coleção legível.
    pub fn open(&self, root: &Path, overrides: Variables) -> Result<OpenedCollection, String> {
        let root = root.canonicalize().map_err(|error| error.to_string())?;
        let collection = load_collection(&root).map_err(|error| error.to_string())?;
        let client =
            build_client(&collection.manifest.settings).map_err(|error| error.to_string())?;
        let mut session = Session::new(client);
        session.overrides = overrides;
        session.persist_environment = true;
        let opened = Arc::new(OpenCollection {
            root,
            session: tokio::sync::Mutex::new(session),
            client_settings: Mutex::new(collection.manifest.settings.clone()),
            sending: Mutex::default(),
            mock: Mutex::default(),
        });

        let mut collections = self
            .collections
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        // A tela mostra uma coleção só: o que seguisse ligado nas outras não teria como parar.
        for previous in collections.iter() {
            previous.close();
        }
        let known = collections.iter().position(|open| open.root == opened.root);
        let collection_id = known.unwrap_or(collections.len());
        if known.is_some() {
            collections[collection_id] = opened;
        } else {
            collections.push(opened);
        }
        Ok(OpenedCollection {
            collection_id,
            collection,
        })
    }

    /// # Errors
    /// Se a tela mandou um id que não foi aberto.
    pub fn get(&self, collection_id: usize) -> Result<Arc<OpenCollection>, String> {
        self.collections
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(collection_id)
            .cloned()
            .ok_or_else(|| "a coleção não está aberta".to_owned())
    }
}
