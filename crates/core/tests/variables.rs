use requisita_core::model::{Environment, Variables};
use requisita_core::variables::{Scope, interpolate};

fn variables(pairs: &[(&str, &str)]) -> Variables {
    let pairs = pairs.iter();
    pairs.map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

fn scope(pairs: &[(&str, &str)]) -> Scope {
    let mut scope = Scope::default();
    scope.push(&variables(pairs));
    scope
}

#[test]
fn precedence_order() {
    let collection = variables(&[("a", "1"), ("b", "1"), ("c", "1"), ("d", "1"), ("e", "1")]);
    let environment = Environment {
        variables: variables(&[("b", "2"), ("c", "2"), ("d", "2"), ("e", "2")]),
        local_variables: variables(&[("c", "3"), ("d", "3"), ("e", "3")]),
        ..Environment::default()
    };
    let runtime = variables(&[("d", "4"), ("e", "4")]);
    let overrides = variables(&[("e", "5")]);
    let scope = Scope::layered(&collection, Some(&environment), &runtime, &overrides);
    let text = interpolate("{{a}}{{b}}{{c}}{{d}}{{e}}", &scope).unwrap();
    assert_eq!(text, "12345");
}

#[test]
fn nested_variable_resolves() {
    let scope = scope(&[
        ("host", "localhost"),
        ("base", "http://{{host}}:{{porta}}"),
        ("porta", "3000"),
    ]);
    let text = interpolate("{{base}}/x", &scope).unwrap();
    assert_eq!(text, "http://localhost:3000/x");
}

#[test]
fn nesting_goes_up_to_ten_levels() {
    let chain = |levels: usize| {
        let mut scope = scope(&[(&format!("v{levels}"), "fim")]);
        for level in 1..levels {
            let next = format!("{{{{v{}}}}}", level + 1);
            scope.push(&variables(&[(&format!("v{level}"), &next)]));
        }
        interpolate("{{v1}}", &scope)
    };
    assert_eq!(chain(10).unwrap(), "fim");
    assert_eq!(chain(11).unwrap_err().cyclic, ["v11"]);
}

#[test]
fn cycle_names_the_variable() {
    let own = interpolate("{{a}}", &scope(&[("a", "x{{a}}")])).unwrap_err();
    assert_eq!(own.cyclic, ["a"]);
    assert!(own.to_string().contains(": a"), "{own}");

    let pair = scope(&[("a", "{{b}}"), ("b", "{{a}}")]);
    let error = interpolate("{{a}} {{falta}}", &pair).unwrap_err();
    assert_eq!(error.cyclic, ["a"]);
    assert_eq!(error.names, ["falta"]);
}

#[test]
fn exponential_expansion_stops() {
    let mut scope = scope(&[("v10", "")]);
    for level in 1..10 {
        let next = format!("{{{{v{}}}}}", level + 1).repeat(10);
        scope.push(&variables(&[(&format!("v{level}"), &next)]));
    }
    let started = std::time::Instant::now();
    assert!(interpolate("{{v1}}", &scope).is_err());
    assert!(started.elapsed().as_secs() < 5);
}

#[test]
fn missing_lists_all_names() {
    let scope = scope(&[("a", "{{interna}}")]);
    let error = interpolate("{{x}}{{a}}{{y}}{{x}}", &scope).unwrap_err();
    assert_eq!(error.names, ["x", "interna", "y"]);
    assert_eq!(error.to_string(), "variáveis sem valor: x, interna, y");
}

#[test]
fn dynamic_variables_have_expected_shape() {
    let value = |name: &str| interpolate(&format!("{{{{{name}}}}}"), &Scope::default()).unwrap();

    let uuid = value("$uuid");
    let sizes: Vec<_> = uuid.split('-').map(str::len).collect();
    assert_eq!(sizes, [8, 4, 4, 4, 12]);
    assert_eq!(&uuid[14..15], "4");
    assert!("89ab".contains(&uuid[19..20]), "{uuid}");
    assert_ne!(uuid, value("$uuid"));

    let now = std::time::UNIX_EPOCH.elapsed().unwrap().as_secs();
    let timestamp: u64 = value("$timestamp").parse().unwrap();
    assert!(now.abs_diff(timestamp) < 5);

    let iso = value("$isoTimestamp");
    let shape: String = iso
        .chars()
        .map(|c| if c.is_ascii_digit() { '0' } else { c })
        .collect();
    assert_eq!(shape, "0000-00-00T00:00:00.000Z");

    for _ in 0..200 {
        assert!(value("$randomInt").parse::<u32>().unwrap() <= 1000);
    }
    let unknown = interpolate("{{$outra}}", &Scope::default()).unwrap_err();
    assert_eq!(unknown.names, ["$outra"]);
}
