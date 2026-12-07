//! Properties of the TLS modes.

use proptest::prelude::*;

use super::*;

fn config() -> ProptestConfig {
    ProptestConfig { cases: 64, failure_persistence: None, ..ProptestConfig::default() }
}

proptest! {
    #![proptest_config(config())]

    /// bf41c37d: verify-ca checks the chain and not the name, so with the public roots any certificate a
    /// public CA issued would pass: without a CA file of its own there is no connector at all.
    #[test]
    fn verify_ca_builds_no_connector_without_a_ca_file(blank in "[ \\t]{0,4}") {
        let err = connector(SslMode::VerifyCa, &blank).err();
        prop_assert_eq!(err, Some(DbError::Tls(crate::i18n::t("engine.ca_required", &[]))));
    }
}
