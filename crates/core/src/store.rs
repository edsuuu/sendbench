//! Lê e grava a coleção em disco. Um arquivo ruim vira [`Problem`]; o resto abre.
//!
//! Nada some em silêncio: arquivo novo usa criação exclusiva, arquivo existente é
//! trocado de uma vez, e o que perderia comentário ou formatação só é regravado
//! com [`Reformat::Allow`].

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Component, Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::model::{
    Collection, Environment, FORMAT, Folder, FolderNode, Manifest, Node, NodeContent, Problem,
    Request, RequestNode, Variables,
};

pub const MANIFEST_FILE: &str = "requisita.yaml";
pub(crate) const FOLDER_FILE: &str = "folder.yaml";
pub(crate) const ENVIRONMENTS_DIR: &str = "environments";
pub const GITIGNORE_FILE: &str = ".gitignore";
const LOCAL_FILES: &str = "*.local.yaml";
/// O Finder cria este arquivo em toda pasta que a pessoa abre.
const FINDER_FILE: &str = ".DS_Store";
const SLUG_CHARS: usize = 60;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("{} não tem {MANIFEST_FILE}", .0.display())]
    NotCollection(PathBuf),
    #[error("a pasta já é uma coleção")]
    AlreadyCollection,
    #[error("a pasta de destino precisa estar vazia")]
    NotEmpty,
    #[error("{0} já existe")]
    Exists(String),
    #[error("{0} não existe mais no disco")]
    Missing(String),
    #[error("{0} tem comentários ou formatação que o Requisita não mantém")]
    WouldLoseFormatting(String),
    #[error("{0} tem erro e não pode ser regravado")]
    Unreadable(String),
    #[error("{0} não aparece na coleção; apague a pasta fora do Requisita")]
    UnknownFile(String),
    #[error("a coleção usa um formato mais novo que este programa")]
    NewerFormat,
    #[error("\"{0}\" não é um caminho válido nesta coleção")]
    OutsideRoot(String),
    #[error("{path}: {source}")]
    Io { path: String, source: io::Error },
}

/// O que fazer com um arquivo que tem comentário ou formatação própria.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reformat {
    Refuse,
    Allow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Written {
    /// O conteúdo é o mesmo; o arquivo não foi tocado.
    Unchanged,
    Saved,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct EnvironmentFile {
    #[serde(default)]
    variables: Variables,
}

/// O pouco de `requisita.yaml` que dá para ler em qualquer versão do formato.
#[derive(Deserialize)]
struct ManifestHeader {
    format: u32,
    #[serde(default)]
    name: String,
}

/// Só escreve num caso: há `*.local.yaml` e o `.gitignore` não tem a linha dele.
///
/// # Errors
/// Falha se `root` não tem `requisita.yaml` ou não pode ser lida.
pub fn load_collection(root: &Path) -> Result<Collection, StoreError> {
    let bytes = read_manifest(root)?;
    let mut loader = Loader {
        root,
        problems: Vec::new(),
    };
    let header: Option<ManifestHeader> = parse(&bytes).ok();
    let (manifest, lossy) = loader.read(MANIFEST_FILE).unwrap_or_else(|| {
        let mut manifest = Manifest::default();
        if let Some(header) = &header {
            manifest.format = header.format;
            manifest.name.clone_from(&header.name);
        }
        (manifest, false)
    });
    let environments = loader.environments()?;
    let children = loader.children("")?;
    Ok(Collection {
        root: root.to_owned(),
        manifest,
        lossy,
        read_only: header.is_none_or(|header| header.format > FORMAT),
        children,
        environments,
        problems: loader.problems,
    })
}

/// Só acrescenta arquivos à pasta.
///
/// # Errors
/// Recusa pasta que já tem `requisita.yaml`.
pub fn create_collection(root: &Path, name: &str) -> Result<(), StoreError> {
    if exists(&root.join(MANIFEST_FILE)) {
        return Err(StoreError::AlreadyCollection);
    }
    fs::create_dir_all(root).map_err(io_error("a pasta da coleção"))?;
    ensure_gitignore(root)?;
    let manifest = Manifest {
        name: name.to_owned(),
        ..Manifest::default()
    };
    match create_file(root, MANIFEST_FILE, &manifest) {
        Err(StoreError::Exists(_)) => Err(StoreError::AlreadyCollection),
        result => result,
    }
}

/// Grava uma coleção importada. Os caminhos saem dos nomes; os de `collection` são ignorados.
///
/// # Errors
/// Recusa pasta com conteúdo. Se a gravação falha no meio, `requisita.yaml` não
/// existe ainda e a pasta não passa por coleção pronta.
pub fn write_collection(root: &Path, collection: &Collection) -> Result<(), StoreError> {
    let destination = "a pasta de destino";
    fs::create_dir_all(root).map_err(io_error(destination))?;
    for entry in fs::read_dir(root).map_err(io_error(destination))? {
        let entry = entry.map_err(io_error(destination))?;
        if entry.file_name() != FINDER_FILE {
            return Err(StoreError::NotEmpty);
        }
    }
    ensure_gitignore(root)?;
    insert_children(root, "", &collection.children)?;
    for environment in &collection.environments {
        let name = insert_environment(root, &environment.name, &environment.variables)?;
        if !environment.local_variables.is_empty() {
            let variables = environment.local_variables.clone();
            create_file(root, &local_file(&name), &EnvironmentFile { variables })?;
        }
    }
    create_file(root, MANIFEST_FILE, &collection.manifest)
}

/// Cria request ou pasta dentro de `parent` (`""` é a raiz) e devolve o caminho dela.
///
/// # Errors
/// Coleção só para leitura, `parent` inválido ou falha de disco. Nome repetido
/// não é erro: ganha o sufixo `-2`.
pub fn create_node(root: &Path, parent: &str, node: &NodeContent) -> Result<String, StoreError> {
    ensure_writable(root)?;
    if !parent.is_empty() && !node_path(root, parent)?.is_dir() {
        return Err(StoreError::Missing(parent.to_owned()));
    }
    insert_node(root, parent, node)
}

/// `rel_path` é o arquivo da request, a pasta ou `requisita.yaml`, conforme o conteúdo.
///
/// # Errors
/// [`StoreError::WouldLoseFormatting`] se o arquivo tem comentário ou formatação
/// própria e `reformat` não permite; [`StoreError::Missing`] se ele foi apagado.
pub fn write_node(
    root: &Path,
    rel_path: &str,
    node: &NodeContent,
    reformat: Reformat,
) -> Result<Written, StoreError> {
    ensure_writable(root)?;
    let change = match node {
        NodeContent::Manifest(manifest) => {
            if rel_path != MANIFEST_FILE {
                return Err(StoreError::OutsideRoot(rel_path.to_owned()));
            }
            if manifest.format > FORMAT {
                return Err(StoreError::NewerFormat);
            }
            plan(root, MANIFEST_FILE, manifest, reformat)?
        }
        NodeContent::Folder(folder) => {
            if !node_path(root, rel_path)?.is_dir() {
                return Err(StoreError::Missing(rel_path.to_owned()));
            }
            plan(root, &format!("{rel_path}/{FOLDER_FILE}"), folder, reformat)?
        }
        NodeContent::Request(request) => {
            let path = request_path(root, rel_path)?;
            if !path.is_file() {
                return Err(StoreError::Missing(rel_path.to_owned()));
            }
            plan(root, rel_path, request, reformat)?
        }
    };
    let Some(change) = change else {
        return Ok(Written::Unchanged);
    };
    change.apply()?;
    Ok(Written::Saved)
}

/// Muda de lugar, de ordem ou os dois. `from` igual a `to` só troca a ordem.
///
/// ponytail: conferir o destino e renomear não é atômico; basta para um app de
/// uma pessoa só. Trocar por `renameat2` ou `MoveFileEx` se aparecer corrida.
///
/// # Errors
/// [`StoreError::Exists`] se o destino existe. Mudar a ordem regrava o arquivo,
/// então um com comentários dá [`StoreError::WouldLoseFormatting`] e fica onde está;
/// com a mesma `seq` ele é movido intacto.
pub fn move_node(root: &Path, from: &str, to: &str, seq: u32) -> Result<(), StoreError> {
    ensure_writable(root)?;
    let source = node_path(root, from)?;
    let is_folder = source.is_dir();
    let target = if is_folder {
        node_path(root, to)?
    } else {
        request_path(root, from)?;
        request_path(root, to)?
    };
    if !exists(&source) {
        return Err(StoreError::Missing(from.to_owned()));
    }
    if to
        .strip_prefix(from)
        .is_some_and(|rest| rest.starts_with('/'))
    {
        return Err(StoreError::OutsideRoot(to.to_owned()));
    }
    if from != to {
        if exists(&target) {
            return Err(StoreError::Exists(to.to_owned()));
        }
        if let Some((parent, _)) = to.rsplit_once('/')
            && !root.join(parent).is_dir()
        {
            return Err(StoreError::Missing(parent.to_owned()));
        }
    }

    let (mut node, current) = if is_folder {
        let folder = read_folder(root, from)?;
        let seq = folder.seq;
        (NodeContent::Folder(folder), seq)
    } else {
        let request: Request = read_file(root, from)?;
        let seq = request.seq;
        (NodeContent::Request(request), seq)
    };
    if current != seq {
        match &mut node {
            NodeContent::Folder(folder) => folder.seq = seq,
            NodeContent::Request(request) => request.seq = seq,
            NodeContent::Manifest(_) => {}
        }
        write_node(root, from, &node, Reformat::Refuse)?;
    }
    if from == to {
        return Ok(());
    }
    fs::rename(source, target).map_err(io_error(from))
}

/// Apaga a request ou a pasta inteira, sem lixeira.
///
/// # Errors
/// [`StoreError::UnknownFile`] se a pasta guarda algo que a pessoa não vê na
/// coleção; nada é apagado.
pub fn delete_node(root: &Path, rel_path: &str) -> Result<(), StoreError> {
    ensure_writable(root)?;
    let path = node_path(root, rel_path)?;
    if path.is_dir() {
        refuse_unknown_files(&path, rel_path)?;
        return fs::remove_dir_all(path).map_err(io_error(rel_path));
    }
    let path = request_path(root, rel_path)?;
    fs::remove_file(path).map_err(io_error(rel_path))
}

/// Cria um ambiente vazio e devolve o nome dele, que é o do arquivo.
///
/// # Errors
/// Coleção só para leitura ou falha de disco.
pub fn create_environment(root: &Path, name: &str) -> Result<String, StoreError> {
    ensure_writable(root)?;
    insert_environment(root, name, &Variables::new())
}

/// Grava `<nome>.yaml` e `<nome>.local.yaml`; se um dos dois não pode ser
/// regravado, nenhum muda.
///
/// # Errors
/// As mesmas de [`write_node`]. Ambiente novo nasce em [`create_environment`].
pub fn save_environment(
    root: &Path,
    environment: &Environment,
    reformat: Reformat,
) -> Result<Written, StoreError> {
    ensure_writable(root)?;
    let name = &environment.name;
    ensure_environment(root, name)?;
    let plan_file = |rel_path: String, variables: &Variables| {
        if variables.is_empty() && !exists(&root.join(&rel_path)) {
            return Ok(None);
        }
        let variables = variables.clone();
        plan(root, &rel_path, &EnvironmentFile { variables }, reformat)
    };
    let public = plan_file(public_file(name), &environment.variables)?;
    let local = plan_file(local_file(name), &environment.local_variables)?;
    if local.is_some() {
        ensure_gitignore(root)?;
    }
    let mut written = Written::Unchanged;
    for change in [public, local].into_iter().flatten() {
        change.apply()?;
        written = Written::Saved;
    }
    Ok(written)
}

/// Grava uma variável em `<ambiente>.local.yaml`, que fica fora do Git, ou a
/// apaga de lá quando `value` é `None`.
///
/// # Errors
/// Ambiente que não existe ou arquivo com comentários, que não é regravado.
pub fn set_local_variable(
    root: &Path,
    environment: &str,
    key: &str,
    value: Option<&str>,
) -> Result<(), StoreError> {
    ensure_writable(root)?;
    ensure_environment(root, environment)?;
    let rel_path = local_file(environment);
    let mut content = if exists(&root.join(&rel_path)) {
        read_file(root, &rel_path)?
    } else {
        EnvironmentFile {
            variables: Variables::new(),
        }
    };
    let previous = match value {
        Some(value) => content.variables.insert(key.to_owned(), value.to_owned()),
        None => content.variables.shift_remove(key),
    };
    if previous.as_deref() == value {
        return Ok(());
    }
    if let Some(change) = plan(root, &rel_path, &content, Reformat::Refuse)? {
        ensure_gitignore(root)?;
        change.apply()?;
    }
    Ok(())
}

pub(crate) fn public_file(environment: &str) -> String {
    format!("{ENVIRONMENTS_DIR}/{environment}.yaml")
}

pub(crate) fn local_file(environment: &str) -> String {
    format!("{ENVIRONMENTS_DIR}/{environment}.local.yaml")
}

fn io_error(path: &str) -> impl FnOnce(io::Error) -> StoreError {
    let path = path.to_owned();
    |source| match source.kind() {
        io::ErrorKind::NotFound => StoreError::Missing(path),
        _ => StoreError::Io { path, source },
    }
}

/// Diferente de `Path::exists`, também vê link simbólico quebrado.
fn exists(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

fn parse<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, serde_saphyr::Error> {
    serde_saphyr::from_slice(bytes)
}

/// YAML como o Requisita grava, com a quebra de linha do arquivo que já existe.
fn render(value: &impl Serialize, current: &[u8]) -> io::Result<Vec<u8>> {
    // Cada valor de uma linha fica em uma linha, para o diff mostrar só o que mudou.
    let options = serde_saphyr::ser_options! { folded_wrap_chars: usize::MAX };
    let text = serde_saphyr::to_string_with_options(value, options).map_err(io::Error::other)?;
    let is_windows = current.windows(2).any(|pair| pair == b"\r\n");
    let text = if is_windows {
        text.replace('\n', "\r\n")
    } else {
        text
    };
    Ok(text.into_bytes())
}

/// Caminho dentro da coleção, sem `..`, sem oculto e sem link simbólico.
fn confine(root: &Path, rel_path: &str) -> Result<PathBuf, StoreError> {
    let outside = || StoreError::OutsideRoot(rel_path.to_owned());
    let mut path = root.to_owned();
    for part in rel_path.split('/') {
        let mut components = Path::new(part).components();
        let is_plain = matches!(
            (components.next(), components.next()),
            (Some(Component::Normal(name)), None) if name == part
        );
        if !is_plain || part.starts_with('.') {
            return Err(outside());
        }
        path.push(part);
        if path.is_symlink() {
            return Err(outside());
        }
    }
    Ok(path)
}

/// Nome que a coleção usa para outra coisa. Ignora maiúsculas porque o disco do
/// macOS e o do Windows também ignoram.
fn is_reserved(rel_path: &str) -> bool {
    let rel_path = rel_path.to_lowercase();
    let file = rel_path.rsplit('/').next();
    let top = rel_path.split('/').next();
    file == Some(MANIFEST_FILE) || file == Some(FOLDER_FILE) || top == Some(ENVIRONMENTS_DIR)
}

fn node_path(root: &Path, rel_path: &str) -> Result<PathBuf, StoreError> {
    if is_reserved(rel_path) {
        return Err(StoreError::OutsideRoot(rel_path.to_owned()));
    }
    confine(root, rel_path)
}

fn request_path(root: &Path, rel_path: &str) -> Result<PathBuf, StoreError> {
    if !rel_path.ends_with(".yaml") {
        return Err(StoreError::OutsideRoot(rel_path.to_owned()));
    }
    node_path(root, rel_path)
}

fn read_manifest(root: &Path) -> Result<Vec<u8>, StoreError> {
    let path = root.join(MANIFEST_FILE);
    if path.is_symlink() || !path.is_file() {
        return Err(StoreError::NotCollection(root.to_owned()));
    }
    fs::read(path).map_err(io_error(MANIFEST_FILE))
}

/// Sem saber o formato não dá para saber se é seguro gravar.
fn ensure_writable(root: &Path) -> Result<(), StoreError> {
    let bytes = read_manifest(root)?;
    let header: ManifestHeader =
        parse(&bytes).map_err(|_| StoreError::Unreadable(MANIFEST_FILE.to_owned()))?;
    if header.format > FORMAT {
        return Err(StoreError::NewerFormat);
    }
    Ok(())
}

fn ensure_environment(root: &Path, name: &str) -> Result<(), StoreError> {
    if name.contains('/') || name.ends_with(".local") {
        return Err(StoreError::OutsideRoot(name.to_owned()));
    }
    // O ponto inicial de um nome como `..` some dentro de `...yaml`; por isso o nome vai sozinho.
    confine(root, name)?;
    let public = confine(root, &public_file(name))?;
    let local = confine(root, &local_file(name))?;
    if !exists(&public) && !exists(&local) {
        return Err(StoreError::Missing(name.to_owned()));
    }
    Ok(())
}

/// Garante que `*.local.yaml` fica fora do Git sem mexer no que a pessoa escreveu.
fn ensure_gitignore(root: &Path) -> Result<(), StoreError> {
    let path = root.join(GITIGNORE_FILE);
    // O Git não segue `.gitignore` que é link: a linha não valeria.
    if path.is_symlink() {
        return Err(StoreError::OutsideRoot(GITIGNORE_FILE.to_owned()));
    }
    let current = match fs::read(&path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
        result => result.map_err(io_error(GITIGNORE_FILE))?,
    };
    let mut lines = current.split(|byte| *byte == b'\n');
    if lines.any(|line| line.trim_ascii_end() == LOCAL_FILES.as_bytes()) {
        return Ok(());
    }
    let needs_break = !current.is_empty() && !current.ends_with(b"\n");
    let line = format!("{}{LOCAL_FILES}\n", if needs_break { "\n" } else { "" });
    let mut options = OpenOptions::new();
    let file = options.append(true).create(true).open(path);
    file.and_then(|mut file| file.write_all(line.as_bytes()))
        .map_err(io_error(GITIGNORE_FILE))
}

fn read_file<T: DeserializeOwned>(root: &Path, rel_path: &str) -> Result<T, StoreError> {
    let bytes = fs::read(confine(root, rel_path)?).map_err(io_error(rel_path))?;
    parse(&bytes).map_err(|_| StoreError::Unreadable(rel_path.to_owned()))
}

fn read_folder(root: &Path, rel_path: &str) -> Result<Folder, StoreError> {
    let file = format!("{rel_path}/{FOLDER_FILE}");
    if exists(&root.join(&file)) {
        return read_file(root, &file);
    }
    Ok(folder_without_description(rel_path))
}

fn folder_without_description(rel_path: &str) -> Folder {
    let name = rel_path.rsplit('/').next().unwrap_or(rel_path);
    Folder {
        name: name.to_owned(),
        ..Folder::default()
    }
}

/// Gravação já conferida, que só falta ir para o disco.
struct Change {
    path: PathBuf,
    rel_path: String,
    bytes: Vec<u8>,
    is_new: bool,
}

/// Confere o arquivo como está agora no disco. `None` se não há o que gravar.
fn plan<T: Serialize + DeserializeOwned>(
    root: &Path,
    rel_path: &str,
    value: &T,
    reformat: Reformat,
) -> Result<Option<Change>, StoreError> {
    let path = confine(root, rel_path)?;
    let is_new = !exists(&path);
    let mut change = Change {
        path,
        rel_path: rel_path.to_owned(),
        bytes: Vec::new(),
        is_new,
    };
    if is_new {
        change.bytes = render(value, b"").map_err(io_error(rel_path))?;
        return Ok(Some(change));
    }
    let current = fs::read(&change.path).map_err(io_error(rel_path))?;
    let known: T = parse(&current).map_err(|_| StoreError::Unreadable(rel_path.to_owned()))?;
    let canonical = render(&known, &current).map_err(io_error(rel_path))?;
    change.bytes = render(value, &current).map_err(io_error(rel_path))?;
    let is_lossy = canonical != current;
    let is_same_value = change.bytes == canonical;
    if is_same_value && (!is_lossy || reformat == Reformat::Refuse) {
        return Ok(None);
    }
    if is_lossy && reformat == Reformat::Refuse {
        return Err(StoreError::WouldLoseFormatting(rel_path.to_owned()));
    }
    Ok(Some(change))
}

impl Change {
    fn apply(self) -> Result<(), StoreError> {
        if self.is_new {
            return create_bytes(&self.path, &self.rel_path, &self.bytes);
        }
        replace_bytes(&self.path, &self.bytes).map_err(io_error(&self.rel_path))
    }
}

/// Grava ao lado e renomeia: quem lê vê o arquivo antigo ou o novo, nunca a metade.
fn replace_bytes(path: &Path, bytes: &[u8]) -> io::Result<()> {
    // Renomear passaria por cima de um arquivo protegido contra escrita.
    let permissions = OpenOptions::new()
        .write(true)
        .open(path)?
        .metadata()?
        .permissions();
    let dir = path.parent().unwrap_or(Path::new("."));
    // Se o processo morrer aqui, a sobra pode ter segredo: o nome cai no `.gitignore`.
    let mut temporary = tempfile::Builder::new()
        .prefix(".")
        .suffix(".local.yaml")
        .tempfile_in(dir)?;
    temporary.write_all(bytes)?;
    temporary.as_file().set_permissions(permissions)?;
    temporary.as_file().sync_all()?;
    temporary.persist(path)?;
    Ok(())
}

fn create_file(root: &Path, rel_path: &str, value: &impl Serialize) -> Result<(), StoreError> {
    let bytes = render(value, b"").map_err(io_error(rel_path))?;
    create_bytes(&root.join(rel_path), rel_path, &bytes)
}

/// Falha com [`StoreError::Exists`] em vez de trocar o que está lá.
fn create_bytes(path: &Path, rel_path: &str, bytes: &[u8]) -> Result<(), StoreError> {
    let mut file = match OpenOptions::new().write(true).create_new(true).open(path) {
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            return Err(StoreError::Exists(rel_path.to_owned()));
        }
        result => result.map_err(io_error(rel_path))?,
    };
    file.write_all(bytes).map_err(|error| {
        // Disco cheio: não deixa um arquivo pela metade com o nome certo.
        let _ = fs::remove_file(path);
        io_error(rel_path)(error)
    })
}

fn insert_children(root: &Path, parent: &str, nodes: &[Node]) -> Result<(), StoreError> {
    for node in nodes {
        match node {
            Node::Folder(folder) => {
                let content = NodeContent::Folder(folder.folder.clone());
                let path = insert_node(root, parent, &content)?;
                insert_children(root, &path, &folder.children)?;
            }
            Node::Request(request) => {
                let content = NodeContent::Request(request.request.clone());
                insert_node(root, parent, &content)?;
            }
        }
    }
    Ok(())
}

fn insert_node(root: &Path, parent: &str, node: &NodeContent) -> Result<String, StoreError> {
    let place = |name: String| match parent {
        "" => name,
        parent => format!("{parent}/{name}"),
    };
    match node {
        NodeContent::Manifest(_) => Err(StoreError::Exists(MANIFEST_FILE.to_owned())),
        NodeContent::Folder(folder) => first_free(&folder.name, |name| {
            let rel_path = place(name);
            if is_reserved(&rel_path) {
                return Err(StoreError::Exists(rel_path));
            }
            let path = root.join(&rel_path);
            fs::create_dir(&path).map_err(|error| match error.kind() {
                io::ErrorKind::AlreadyExists => StoreError::Exists(rel_path.clone()),
                _ => io_error(&rel_path)(error),
            })?;
            create_file(root, &format!("{rel_path}/{FOLDER_FILE}"), folder).inspect_err(|_| {
                // Só apaga se estiver vazia, que é como acabou de nascer.
                let _ = fs::remove_dir(&path);
            })?;
            Ok(rel_path)
        }),
        NodeContent::Request(request) => first_free(&request.name, |name| {
            let rel_path = place(format!("{name}.yaml"));
            if is_reserved(&rel_path) {
                return Err(StoreError::Exists(rel_path));
            }
            create_file(root, &rel_path, request)?;
            Ok(rel_path)
        }),
    }
}

fn insert_environment(
    root: &Path,
    name: &str,
    variables: &Variables,
) -> Result<String, StoreError> {
    let dir = confine(root, ENVIRONMENTS_DIR)?;
    fs::create_dir_all(dir).map_err(io_error(ENVIRONMENTS_DIR))?;
    let content = EnvironmentFile {
        variables: variables.clone(),
    };
    first_free(name, |name| {
        // Um `.local.yaml` solto entraria no ambiente novo sem ninguém pedir.
        if exists(&root.join(local_file(&name))) {
            return Err(StoreError::Exists(name));
        }
        create_file(root, &public_file(&name), &content)?;
        Ok(name)
    })
}

/// Tenta `nome`, `nome-2`, `nome-3`... até a criação exclusiva dar certo.
fn first_free(
    name: &str,
    create: impl Fn(String) -> Result<String, StoreError>,
) -> Result<String, StoreError> {
    let slug = slug(name);
    let mut attempt = create(slug.clone());
    let mut suffix = 2;
    while matches!(attempt, Err(StoreError::Exists(_))) {
        attempt = create(format!("{slug}-{suffix}"));
        suffix += 1;
    }
    attempt
}

/// Nome de arquivo a partir do nome dado pela pessoa: sem acento, espaço nem pontuação.
/// Outros alfabetos ficam como estão.
pub(crate) fn slug(name: &str) -> String {
    let mut slug = String::new();
    for letter in name.chars().flat_map(char::to_lowercase) {
        // Acento em código separado (`a` seguido de U+0301).
        if ('\u{300}'..='\u{36f}').contains(&letter) {
            continue;
        }
        let letter = without_accent(letter);
        if letter.is_alphanumeric() {
            slug.push(letter);
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug: String = slug.chars().take(SLUG_CHARS).collect();
    match slug.trim_end_matches('-') {
        "" => "sem-nome".to_owned(),
        slug => slug.to_owned(),
    }
}

fn without_accent(letter: char) -> char {
    match letter {
        'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        other => other,
    }
}

/// Recusa o que o [`Loader`] pula sem avisar: ao mudar um, mude o outro.
fn refuse_unknown_files(dir: &Path, rel_dir: &str) -> Result<(), StoreError> {
    for entry in fs::read_dir(dir).map_err(io_error(rel_dir))? {
        let entry = entry.map_err(io_error(rel_dir))?;
        let kind = entry.file_type().map_err(io_error(rel_dir))?;
        let file_name = entry.file_name();
        let rel_path = format!("{rel_dir}/{}", file_name.to_string_lossy());
        // Nome fora de UTF-8 não aparece na tela.
        let Some(name) = file_name.to_str() else {
            return Err(StoreError::UnknownFile(rel_path));
        };
        if name == FINDER_FILE {
            continue;
        }
        // Um `requisita.yaml` aqui dentro é de outra coleção.
        let is_shown_file = kind.is_file() && name.ends_with(".yaml") && name != MANIFEST_FILE;
        if name.starts_with('.') || !(kind.is_dir() || is_shown_file) {
            return Err(StoreError::UnknownFile(rel_path));
        }
        if kind.is_dir() {
            refuse_unknown_files(&entry.path(), &rel_path)?;
        }
    }
    Ok(())
}

struct Loader<'a> {
    root: &'a Path,
    problems: Vec<Problem>,
}

impl Loader<'_> {
    /// O conteúdo e se regravá-lo mudaria o arquivo. `None` se não serve; o motivo
    /// entra em `problems`.
    fn read<T: Serialize + DeserializeOwned>(&mut self, rel_path: &str) -> Option<(T, bool)> {
        let mut problem = |line, message| {
            self.problems.push(Problem {
                path: rel_path.to_owned(),
                line,
                message,
            });
        };
        let bytes = match fs::read(self.root.join(rel_path)) {
            Ok(bytes) => bytes,
            Err(error) => {
                problem(None, error.to_string());
                return None;
            }
        };
        match parse::<T>(&bytes) {
            Ok(value) => {
                let is_lossy = !render(&value, &bytes).is_ok_and(|rendered| rendered == bytes);
                Some((value, is_lossy))
            }
            Err(error) => {
                let line = error.location().map(|location| location.line());
                // Sem o trecho do arquivo, que pode ter segredo de `*.local.yaml`.
                problem(line, error.without_snippet().to_string());
                None
            }
        }
    }

    /// Nomes em `rel_dir`, sem ocultos nem link simbólico, que poderia sair da coleção.
    fn list(&self, rel_dir: &str) -> Result<Vec<(String, bool)>, StoreError> {
        let mut entries = Vec::new();
        for entry in fs::read_dir(self.root.join(rel_dir)).map_err(io_error(rel_dir))? {
            let entry = entry.map_err(io_error(rel_dir))?;
            let kind = entry.file_type().map_err(io_error(rel_dir))?;
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            if kind.is_symlink() || name.starts_with('.') {
                continue;
            }
            entries.push((name, kind.is_dir()));
        }
        entries.sort();
        Ok(entries)
    }

    fn children(&mut self, rel_dir: &str) -> Result<Vec<Node>, StoreError> {
        let mut nodes: Vec<(u32, Node)> = Vec::new();
        for (name, is_dir) in self.list(rel_dir)? {
            let path = if rel_dir.is_empty() {
                name.clone()
            } else {
                format!("{rel_dir}/{name}")
            };
            if is_dir {
                if path == ENVIRONMENTS_DIR {
                    continue;
                }
                let (folder, lossy) = self.folder(&path);
                let children = self.children(&path)?;
                nodes.push((
                    folder.seq,
                    Node::Folder(FolderNode {
                        path,
                        lossy,
                        folder,
                        children,
                    }),
                ));
                continue;
            }
            if [MANIFEST_FILE, FOLDER_FILE].contains(&name.as_str()) || !name.ends_with(".yaml") {
                continue;
            }
            if let Some((request, lossy)) = self.read::<Request>(&path) {
                nodes.push((
                    request.seq,
                    Node::Request(RequestNode {
                        path,
                        lossy,
                        request,
                    }),
                ));
            }
        }
        nodes.sort_by_key(|(seq, _)| *seq);
        Ok(nodes.into_iter().map(|(_, node)| node).collect())
    }

    fn folder(&mut self, path: &str) -> (Folder, bool) {
        let file = format!("{path}/{FOLDER_FILE}");
        let absolute = self.root.join(&file);
        let described = if absolute.is_file() && !absolute.is_symlink() {
            self.read(&file)
        } else {
            None
        };
        described.unwrap_or_else(|| (folder_without_description(path), false))
    }

    fn environments(&mut self) -> Result<Vec<Environment>, StoreError> {
        let dir = self.root.join(ENVIRONMENTS_DIR);
        if !dir.is_dir() || dir.is_symlink() {
            return Ok(Vec::new());
        }
        let mut environments: Vec<Environment> = Vec::new();
        let mut has_local = false;
        for (file, is_dir) in self.list(ENVIRONMENTS_DIR)? {
            let Some(stem) = file.strip_suffix(".yaml").filter(|_| !is_dir) else {
                continue;
            };
            let (name, is_local) = match stem.strip_suffix(".local") {
                Some(name) => (name, true),
                None => (stem, false),
            };
            has_local |= is_local;
            let path = format!("{ENVIRONMENTS_DIR}/{file}");
            let Some((content, lossy)) = self.read::<EnvironmentFile>(&path) else {
                continue;
            };
            let index = environments.iter().position(|known| known.name == name);
            let index = index.unwrap_or_else(|| {
                environments.push(Environment {
                    name: name.to_owned(),
                    ..Environment::default()
                });
                environments.len() - 1
            });
            let environment = &mut environments[index];
            if is_local {
                environment.local_variables = content.variables;
                environment.local_lossy = lossy;
            } else {
                environment.variables = content.variables;
                environment.lossy = lossy;
            }
        }
        // Quem criou o arquivo à mão também conta com o segredo fora do Git.
        if has_local && let Err(error) = ensure_gitignore(self.root) {
            self.problems.push(Problem {
                path: GITIGNORE_FILE.to_owned(),
                line: None,
                message: format!(
                    "falta a linha {LOCAL_FILES}, e os segredos podem entrar no Git: {error}"
                ),
            });
        }
        Ok(environments)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REQUEST: &str = "name: A\nmethod: GET\nurl: http://a\n";

    fn collection(files: &[(&str, &str)]) -> (tempfile::TempDir, Collection) {
        let dir = crate::test_support::temp_dir();
        for (path, content) in files {
            let path = dir.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, content).unwrap();
        }
        let collection = load_collection(dir.path()).unwrap();
        (dir, collection)
    }

    #[test]
    fn reads_tree_in_seq_order_and_joins_local_environment() {
        let (_dir, collection) = collection(&[
            ("requisita.yaml", "format: 1\nname: Demo\n"),
            ("environments/dev.yaml", "variables:\n  porta: 3000\n"),
            ("environments/dev.local.yaml", "variables:\n  token: abc\n"),
            ("b/x.yaml", "name: X\nseq: 2\nmethod: GET\nurl: http://a\n"),
            ("b/y.yaml", "name: Y\nseq: 1\nmethod: GET\nurl: http://a\n"),
        ]);
        let Node::Folder(folder) = &collection.children[0] else {
            panic!("esperava pasta");
        };
        let paths: Vec<_> = folder
            .children
            .iter()
            .map(|node| match node {
                Node::Request(request) => request.path.as_str(),
                Node::Folder(folder) => folder.path.as_str(),
            })
            .collect();
        assert_eq!(paths, ["b/y.yaml", "b/x.yaml"]);
        let environment = collection.environment("dev").unwrap();
        assert_eq!(environment.variables["porta"], "3000");
        assert_eq!(environment.local_variables["token"], "abc");
    }

    #[test]
    fn broken_file_becomes_problem_and_the_rest_opens() {
        let (_dir, collection) = collection(&[
            ("requisita.yaml", "format: 1\nname: Demo\n"),
            ("boa.yaml", REQUEST),
            ("ruim.yaml", "name: A\nmethod: [\n"),
        ]);
        assert!(collection.request("boa.yaml").is_some());
        assert_eq!(collection.problems[0].path, "ruim.yaml");
        assert!(collection.problems[0].line.is_some());
    }
}
