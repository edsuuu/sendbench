//! O menu do macOS, item por item. Nos outros sistemas o app não tem menu.

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() {
    use sendbench_app_lib::exit;
    use tauri::menu::MenuItemKind;
    use tauri::test::mock_app;

    let expected: &[(&str, &[&str])] = &[
        (
            "sendbench",
            &[
                "Sobre o sendbench",
                "",
                "Serviços",
                "",
                "Ocultar sendbench",
                "Ocultar Outros",
                "",
                "Encerrar sendbench",
            ],
        ),
        ("Arquivo", &["Fechar Janela"]),
        (
            "Editar",
            &[
                "Desfazer",
                "Refazer",
                "",
                "Cortar",
                "Copiar",
                "Colar",
                "Selecionar Tudo",
            ],
        ),
        ("Visualizar", &["Entrar em Tela Cheia"]),
        ("Janela", &["Minimizar", "Zoom", "", "Fechar Janela"]),
        ("Ajuda", &[]),
    ];

    let app = mock_app();
    let menu = exit::menu(app.handle()).unwrap();
    let submenus = menu.items().unwrap();
    let titles = submenus.iter().map(|item| item.as_submenu().unwrap());
    let texts: Vec<(String, Vec<String>)> = titles
        .map(|submenu| {
            let items = submenu.items().unwrap();
            let items = items.iter().map(|item| match item {
                MenuItemKind::MenuItem(item) => item.text().unwrap(),
                MenuItemKind::Predefined(item) => item.text().unwrap(),
                _ => panic!("item de menu de outro tipo"),
            });
            (submenu.text().unwrap(), items.collect())
        })
        .collect();
    assert_eq!(texts.len(), expected.len(), "{texts:?}");
    for ((title, items), (expected_title, expected_items)) in texts.iter().zip(expected) {
        assert_eq!(title, expected_title);
        assert_eq!(items, expected_items, "{title}");
    }
}
