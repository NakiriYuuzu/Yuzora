//! Properties for the fixes to how a host is named and told apart: names that
//! reach a shell or ssh's options are refused (7b15e2cc), and a profile keeps
//! its id exactly while it reaches the same server (45aa68a4, df9837bf,
//! de95a3a7; b12d78ce's stale session is keyed by that id).

use super::*;
use crate::testing::TestWorld;
use proptest::prelude::*;
use std::collections::HashSet;
use std::sync::Arc;
use yuzora_core::secrets::{MemoryStore, SecretError, SecretKey, SecretStore};

fn config(cases: u32) -> ProptestConfig {
    ProptestConfig { cases, failure_persistence: None, ..ProptestConfig::default() }
}

/// What OpenSSH keeps out of a name it takes from outside its config.
const SHELL: &[char] = &['\'', '`', '"', '$', '\\', ';', '&', '<', '>', '|', '(', ')', '{', '}', ' ', '\t', '\n'];

fn plain() -> impl Strategy<Value = String> {
    "[a-z0-9][a-z0-9._-]{0,10}"
}

/// A name with one shell character inside it, or an option's leading `-`.
fn spoiled() -> impl Strategy<Value = String> {
    prop_oneof![
        (plain(), prop::sample::select(SHELL), plain()).prop_map(|(a, c, b)| format!("{a}{c}{b}")),
        plain().prop_map(|a| format!("-{a}")),
    ]
}

const SSH_CONFIG: &str = "Host nas\n  HostName nas.local\n  Port 2222\n  User admin\nHost work\n  HostName 10.0.0.5\n  ProxyCommand nc -X connect -x gw.corp:3128 %h %p\nHost inside\n  HostName 10.0.0.5\n  ProxyJump bastion\n";

#[derive(Clone, Debug)]
enum Edit {
    Name(String),
    Host(&'static str),
    Port(Option<u16>),
    User(Option<&'static str>),
    Jump(Option<&'static str>),
    Key(Option<&'static str>),
}

fn edit() -> impl Strategy<Value = Edit> {
    prop_oneof![
        1 => "[a-z]{1,6}".prop_map(Edit::Name),
        3 => prop::sample::select(vec!["nas", "nas.local", "work", "inside", "10.0.0.5", "h.example"]).prop_map(Edit::Host),
        1 => prop::sample::select(vec![None, Some(22), Some(2222), Some(2200)]).prop_map(Edit::Port),
        1 => prop::sample::select(vec![None, Some("admin"), Some("tester"), Some("root")]).prop_map(Edit::User),
        1 => prop::sample::select(vec![None, Some("none"), Some("bastion"), Some("bastion-2"), Some("jump@bastion:2200")]).prop_map(Edit::Jump),
        1 => prop::sample::select(vec![None, Some("~/.ssh/other")]).prop_map(Edit::Key),
    ]
}

fn apply(p: &mut Profile, e: &Edit) {
    match e {
        Edit::Name(n) => p.name = n.clone(),
        Edit::Host(h) => p.host = (*h).to_owned(),
        Edit::Port(port) => p.port = *port,
        Edit::User(u) => p.user = u.map(str::to_owned),
        Edit::Jump(j) => p.proxy_jump = j.map(str::to_owned),
        Edit::Key(k) => p.identity_file = k.map(str::to_owned),
    }
}

/// A credential store that refuses every write (a locked keychain).
struct Refusing(MemoryStore);

impl SecretStore for Refusing {
    fn set(&self, _: &SecretKey, _: &str) -> std::result::Result<(), SecretError> {
        Err(SecretError::Denied("refused".into()))
    }
    fn get(&self, key: &SecretKey) -> std::result::Result<Option<String>, SecretError> {
        self.0.get(key)
    }
    fn delete(&self, key: &SecretKey) -> std::result::Result<(), SecretError> {
        self.0.delete(key)
    }
}

proptest! {
    #![proptest_config(config(64))]

    #[test]
    fn a_name_with_shell_or_option_characters_reaches_neither_ssh_nor_a_profile(user in plain(), host in plain(), bad in spoiled(), in_user in any::<bool>()) {
        let w = TestWorld::new("prop-unsafe-name");
        let ctx = w.context();
        let (user, host) = if in_user { (bad, host) } else { (user, bad) };
        prop_assert!(lookup(&ctx, &[], &format!("dest:{user}@{host}")).is_err(), "dest:{}@{}", user, host);
        let p = Profile { host: host.clone(), user: Some(user.clone()), ..Default::default() };
        prop_assert_eq!(save_profile(&ctx, p).map_err(|e| e.kind), Err(ErrorKind::Invalid));
    }

    #[test]
    fn an_ssh_argv_ends_its_options_before_the_destination(user in plain(), host in plain(), port in prop::option::of(1u16..), alias in "[a-z][a-z0-9-]{0,8}") {
        let w = TestWorld::new("prop-argv");
        w.write_ssh_config(&format!("Host {alias}\n  HostName {host}\n"));
        let ctx = w.context();
        let key = match port {
            Some(p) => format!("dest:{user}@{host}:{p}"),
            None => format!("dest:{user}@{host}"),
        };
        let argv = lookup(&ctx, &[], &key).unwrap().ssh_argv();
        prop_assert_eq!(&argv[argv.len() - 2..], &["--".to_owned(), format!("{user}@{host}")]);
        prop_assert_eq!(argv.iter().filter(|a| *a == "--").count(), 1);
        prop_assert_eq!(lookup(&ctx, &[], &alias).unwrap().ssh_argv(), ["ssh", "--", alias.as_str()]);
    }
}

proptest! {
    #![proptest_config(config(64))]

    #[test]
    fn a_profile_keeps_its_id_exactly_while_it_reaches_the_same_server(edits in prop::collection::vec(edit(), 1..12)) {
        let w = TestWorld::new("prop-profile-id");
        w.write_ssh_config(SSH_CONFIG);
        let ctx = w.context();
        let other = save_profile(&ctx, Profile { host: "other.example".into(), ..Default::default() }).unwrap();
        let mut id = save_profile(&ctx, Profile { host: "h.example".into(), ..Default::default() }).unwrap();
        let mut seen: HashSet<String> = [other, id.clone()].into();
        // Where connecting goes: the account, the address and the way there.
        let reach = |id: &str| {
            let r = lookup(&ctx, &[], &format!("profile:{id}")).unwrap().resolved;
            (r.user, r.hostname, r.port, r.proxy_jump, r.proxy_command)
        };
        for e in edits {
            let before = reach(&id);
            let mut p = profiles(&ctx).into_iter().find(|p| p.id == id).unwrap();
            apply(&mut p, &e);
            let next = save_profile(&ctx, p).unwrap();
            let after = reach(&next);
            prop_assert_eq!(next == id, before == after, "{:?}: {:?} -> {:?}", e, before, after);
            if next != id {
                prop_assert!(seen.insert(next.clone()), "an id came back: {}", next);
                prop_assert!(lookup(&ctx, &[], &format!("profile:{id}")).is_err(), "the old id still finds a host");
            }
            prop_assert_eq!(profiles(&ctx).len(), 2);
            id = next;
        }
    }

    #[test]
    fn a_save_whose_password_cannot_be_stored_changes_no_profile(edits in prop::collection::vec(edit(), 0..6), new in any::<bool>(), password in "[a-z]{1,8}") {
        let w = TestWorld::new("prop-save-refused");
        w.write_ssh_config(SSH_CONFIG);
        let ctx = crate::context::Context { secrets: Arc::new(Refusing(MemoryStore::default())), ..w.context() };
        save_profile(&ctx, Profile { host: "h.example".into(), ..Default::default() }).unwrap();
        let before = profiles(&ctx);
        let mut p = if new { Profile { host: "new.example".into(), ..Default::default() } } else { before[0].clone() };
        for e in &edits {
            apply(&mut p, e);
        }
        let m = crate::session::Manager::new(ctx.clone());
        prop_assert!(m.save_profile(p, Some(&password)).is_err());
        prop_assert_eq!(profiles(&ctx), before);
    }

    #[test]
    fn a_new_id_is_past_every_id_there_is(ids in prop::collection::vec(0u128..u128::MAX, 0..8)) {
        let list: Vec<Profile> = ids.iter().map(|n| Profile { id: format!("{n:x}"), host: "h".into(), ..Default::default() }).collect();
        let next = u128::from_str_radix(&new_id(&list), 16).unwrap();
        prop_assert!(ids.iter().all(|n| next > *n), "{:x} among {:x?}", next, ids);
    }
}
