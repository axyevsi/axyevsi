//! Unit & integration tests for the axy package manager.

use axy::db::Db;
use axy::deps;
use axy::package::{version_cmp, Dep, DepOp, Manifest};
use axy::repo::Index;
use std::cmp::Ordering;

fn mf(name: &str, version: &str, depends: &[&str]) -> Manifest {
    Manifest {
        name: name.to_string(),
        version: version.to_string(),
        release: 1,
        description: String::new(),
        arch: "x86_64".to_string(),
        license: String::new(),
        url: String::new(),
        depends: depends.iter().map(|s| s.to_string()).collect(),
        provides: vec![],
        conflicts: vec![],
        files: vec![],
        size: 0,
        sha256: String::new(),
    }
}

#[test]
fn version_ordering() {
    assert_eq!(version_cmp("1.2.10", "1.2.9"), Ordering::Greater);
    assert_eq!(version_cmp("1.0.0", "1.0.0"), Ordering::Equal);
    assert_eq!(version_cmp("2.0", "1.9.9"), Ordering::Greater);
    assert_eq!(version_cmp("0.9", "1.0"), Ordering::Less);
}

#[test]
fn dep_parsing() {
    let d = Dep::parse("libfoo>=1.2").unwrap();
    assert_eq!(d.name, "libfoo");
    assert_eq!(d.op, DepOp::Ge);
    assert_eq!(d.version.as_deref(), Some("1.2"));

    let d = Dep::parse("bar").unwrap();
    assert_eq!(d.name, "bar");
    assert_eq!(d.op, DepOp::Any);

    assert!(Dep::parse("foo>=1.0").unwrap().satisfied_by("1.5"));
    assert!(!Dep::parse("foo>=2.0").unwrap().satisfied_by("1.5"));
    assert!(Dep::parse("foo<2.0").unwrap().satisfied_by("1.5"));
    assert!(Dep::parse("foo==1.5").unwrap().satisfied_by("1.5"));
}

#[test]
fn resolve_order_and_transitivity() {
    let index = Index {
        format: 1,
        name: "test".to_string(),
        packages: vec![
            mf("libfoo", "1.0.0", &[]),
            mf("hello", "2.0.0", &["libfoo>=1.0"]),
            mf("tool", "0.1.0", &["hello"]),
        ],
    };
    let db = Db::default();
    let plan = deps::resolve(&index, &db, &["tool".to_string()]).unwrap();
    let names: Vec<&str> = plan.order.iter().map(|m| m.name.as_str()).collect();
    // deps must come before dependents
    assert_eq!(names, vec!["libfoo", "hello", "tool"]);
}

#[test]
fn resolve_skips_satisfied() {
    let index = Index {
        format: 1,
        name: "test".to_string(),
        packages: vec![mf("libfoo", "1.0.0", &[]), mf("hello", "2.0.0", &["libfoo>=1.0"])],
    };
    let mut db = Db::default();
    db.add(&mf("libfoo", "1.2.0", &[]));
    let plan = deps::resolve(&index, &db, &["hello".to_string()]).unwrap();
    let names: Vec<&str> = plan.order.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, vec!["hello"]);
}

#[test]
fn resolve_missing_dep_errors() {
    let index = Index {
        format: 1,
        name: "test".to_string(),
        packages: vec![mf("hello", "2.0.0", &["libfoo>=1.0"])],
    };
    let db = Db::default();
    assert!(deps::resolve(&index, &db, &["hello".to_string()]).is_err());
}

#[test]
fn find_newest_version() {
    let index = Index {
        format: 1,
        name: "test".to_string(),
        packages: vec![
            mf("foo", "1.0.0", &[]),
            mf("foo", "2.1.0", &[]),
            mf("foo", "2.0.5", &[]),
        ],
    };
    assert_eq!(index.find("foo").unwrap().version, "2.1.0");
}
