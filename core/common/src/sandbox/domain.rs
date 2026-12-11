//! Security-domain origins and cross-domain permissions.
//!
//! This module implements the pure part of the Flash sandbox model: the
//! origin of a piece of content and the [`DomainPermissions`] an owner can
//! grant to other domains.
//!
//! Origins are compared by scheme and exact host, regardless of port. Host
//! matching is ASCII case-insensitive.

use std::collections::HashSet;
use std::net::Ipv6Addr;

use url::{Host, Url};

use crate::sandbox::SandboxType;

/// Permissions granted by a content owner to other domains.
#[derive(Clone, Debug, Default)]
pub struct DomainPermissions {
    domains: HashSet<String>,
    insecure_domains: HashSet<String>,
    allow_all: bool,
    allow_all_insecure: bool,
}

impl DomainPermissions {
    /// Grant access to `value`.
    ///
    /// `value` is either exactly `*` (global wildcard), a bare host literal,
    /// or a full URL whose host is granted. Only the literal `*` is a
    /// wildcard; any other `*` or a bare `host:port` is rejected. When
    /// `insecure` is set the grant also permits access from non-HTTPS
    /// origins.
    pub fn allow(&mut self, value: &str, insecure: bool) {
        if value == "*" {
            self.allow_all = true;
            if insecure {
                self.allow_all_insecure = true;
            }
            return;
        }

        let Some(host) = extract_host(value) else {
            return;
        };

        if insecure {
            self.insecure_domains.insert(host);
        } else {
            self.domains.insert(host);
        }
    }

    fn allows_host(&self, host: &str, insecure: bool) -> bool {
        // Grants are stored lowercased; avoid the allocation for hosts that
        // are already lowercase.
        let lowercased;
        let lookup = if host.bytes().any(|b| b.is_ascii_uppercase()) {
            lowercased = host.to_ascii_lowercase();
            &lowercased
        } else {
            host
        };

        if insecure {
            self.allow_all_insecure || self.insecure_domains.contains(lookup)
        } else {
            self.allow_all
                || self.domains.contains(lookup)
                || self.insecure_domains.contains(lookup)
        }
    }

    fn allows_wildcard(&self, insecure: bool) -> bool {
        if insecure {
            self.allow_all_insecure
        } else {
            self.allow_all
        }
    }
}

/// The origin of a piece of content.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ContentOrigin {
    /// Content loaded from a remote URL.
    Remote {
        /// URL scheme, lowercased ASCII.
        scheme: String,
        /// URL host, lowercased ASCII literal (IPv6 without brackets).
        host: String,
    },
    /// Local content with filesystem access.
    LocalWithFile,
    /// Local content with network access.
    LocalWithNetwork,
    /// Locally trusted content.
    LocalTrusted,
    /// An AIR application.
    Application,
    /// Any source without a usable host.
    Other,
}

impl ContentOrigin {
    /// Build an origin from the sandbox type and the content URL.
    pub fn from_url(sandbox: SandboxType, url: &str) -> Self {
        match sandbox {
            SandboxType::LocalWithFile => Self::LocalWithFile,
            SandboxType::LocalWithNetwork => Self::LocalWithNetwork,
            SandboxType::LocalTrusted => Self::LocalTrusted,
            SandboxType::Application => Self::Application,
            SandboxType::Remote => {
                let Ok(url) = Url::parse(url) else {
                    return Self::Other;
                };
                let Some(host) = url.host_str().and_then(normalize_host_literal) else {
                    return Self::Other;
                };
                Self::Remote {
                    scheme: url.scheme().to_ascii_lowercase(),
                    host,
                }
            }
        }
    }

    /// Whether the two origins are the same origin.
    pub fn is_same_domain(&self, other: &Self) -> bool {
        match (self, other) {
            (
                Self::Remote { scheme, host },
                Self::Remote {
                    scheme: other_scheme,
                    host: other_host,
                },
            ) => scheme.eq_ignore_ascii_case(other_scheme) && host.eq_ignore_ascii_case(other_host),
            (Self::LocalWithFile, Self::LocalWithFile)
            | (Self::LocalWithNetwork, Self::LocalWithNetwork)
            | (Self::LocalTrusted, Self::LocalTrusted)
            | (Self::Application, Self::Application) => true,
            _ => false,
        }
    }

    /// Whether `accessor` may access this origin, given the permissions
    /// granted by this (target) origin.
    pub fn allows_accessor(&self, permissions: &DomainPermissions, accessor: &Self) -> bool {
        // Sources without a usable host are conservatively isolated.
        if matches!(self, Self::Other) || matches!(accessor, Self::Other) {
            return false;
        }

        if self.is_same_domain(accessor) {
            return true;
        }

        // Applications have no reliable cross-class identity here.
        if matches!(self, Self::Application) || matches!(accessor, Self::Application) {
            return false;
        }

        // A trusted accessor may also reach local-with-filesystem content.
        if matches!(accessor, Self::LocalTrusted) {
            return true;
        }

        // local-with-filesystem is otherwise isolated from other sandboxes.
        if matches!(self, Self::LocalWithFile) || matches!(accessor, Self::LocalWithFile) {
            return false;
        }

        match (self, accessor) {
            (
                Self::Remote { scheme, host },
                Self::Remote {
                    scheme: accessor_scheme,
                    host: accessor_host,
                },
            ) => {
                let target_http = scheme.eq_ignore_ascii_case("http");
                let accessor_https = is_https(accessor_scheme);

                if target_http && accessor_https && host.eq_ignore_ascii_case(accessor_host) {
                    return true;
                }

                // An HTTPS target with a non-HTTPS accessor may only be
                // reached through an insecure grant.
                let insecure_access = is_https(scheme) && !accessor_https;
                permissions.allows_host(accessor_host, insecure_access)
            }
            (Self::Remote { scheme, .. }, Self::LocalWithNetwork) => {
                // local-with-networking reaches remote content only through
                // the global wildcard; HTTPS targets need the insecure one.
                permissions.allows_wildcard(is_https(scheme))
            }
            (Self::LocalTrusted, Self::Remote { host, .. }) => {
                // Remote content reaching trusted content needs an explicit
                // grant for the accessor's host.
                permissions.allows_host(host, false)
            }
            _ => false,
        }
    }
}

fn is_https(scheme: &str) -> bool {
    scheme.eq_ignore_ascii_case("https")
}

/// Accept a full URL or a bare host literal and return the normalized host.
fn extract_host(value: &str) -> Option<String> {
    if value.contains("://") {
        Url::parse(value)
            .ok()?
            .host_str()
            .and_then(normalize_host_literal)
    } else {
        normalize_host_literal(value)
    }
}

/// Normalize a bare host with the same rules as a URL host.
fn normalize_host_literal(value: &str) -> Option<String> {
    if value.is_empty() || value.contains('*') || value.chars().any(char::is_whitespace) {
        return None;
    }

    // URL hosts require brackets around IPv6 addresses, but grants accept bare IPv6 too.
    if let Ok(address) = value.parse::<Ipv6Addr>() {
        return Some(address.to_string());
    }

    match Host::parse(value).ok()? {
        // Host parsing can decode percent escapes and normalize Unicode characters.
        Host::Domain(domain) if !domain.contains('*') => Some(domain),
        Host::Domain(_) => None,
        Host::Ipv4(address) => Some(address.to_string()),
        Host::Ipv6(address) => Some(address.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn remote(url: &str) -> ContentOrigin {
        ContentOrigin::from_url(SandboxType::Remote, url)
    }

    fn local_file() -> ContentOrigin {
        ContentOrigin::from_url(SandboxType::LocalWithFile, "file:///movie.swf")
    }

    fn local_net() -> ContentOrigin {
        ContentOrigin::from_url(SandboxType::LocalWithNetwork, "file:///movie.swf")
    }

    fn trusted() -> ContentOrigin {
        ContentOrigin::from_url(SandboxType::LocalTrusted, "file:///movie.swf")
    }

    fn app() -> ContentOrigin {
        ContentOrigin::from_url(SandboxType::Application, "app://movie")
    }

    fn perms(grants: &[(&str, bool)]) -> DomainPermissions {
        let mut permissions = DomainPermissions::default();
        for (value, insecure) in grants {
            permissions.allow(value, *insecure);
        }
        permissions
    }

    #[test]
    fn from_url_extracts_host_from_full_url() {
        assert_eq!(
            remote("https://Example.COM:443/some/path/*.swf?q=1#frag"),
            ContentOrigin::Remote {
                scheme: "https".into(),
                host: "example.com".into(),
            }
        );
        assert_eq!(
            remote("http://user@example.com/a/b"),
            ContentOrigin::Remote {
                scheme: "http".into(),
                host: "example.com".into(),
            }
        );
    }

    #[test]
    fn from_url_rejects_hostless_and_wildcard_hosts() {
        assert_eq!(remote("data:text/plain,hello"), ContentOrigin::Other);
        assert_eq!(remote("not a url"), ContentOrigin::Other);
        assert_eq!(remote("file:///movie.swf"), ContentOrigin::Other);
        assert_eq!(remote("http://*/movie.swf"), ContentOrigin::Other);
    }

    #[test]
    fn from_url_uses_sandbox_for_local_types() {
        assert_eq!(
            ContentOrigin::from_url(SandboxType::LocalWithFile, "https://example.com"),
            ContentOrigin::LocalWithFile
        );
        assert_eq!(
            ContentOrigin::from_url(SandboxType::LocalWithNetwork, "https://example.com"),
            ContentOrigin::LocalWithNetwork
        );
        assert_eq!(
            ContentOrigin::from_url(SandboxType::LocalTrusted, "https://example.com"),
            ContentOrigin::LocalTrusted
        );
        assert_eq!(
            ContentOrigin::from_url(SandboxType::Application, "https://example.com"),
            ContentOrigin::Application
        );
    }

    #[test]
    fn same_domain_matches_host_case_and_ignores_ports() {
        assert!(remote("http://Example.com").is_same_domain(&remote("http://example.com:80")));
        assert!(remote("https://example.com").is_same_domain(&remote("HTTPS://EXAMPLE.COM:443")));
        assert!(remote("https://example.com/a").is_same_domain(&remote("https://example.com/b")));
        assert!(!remote("http://example.com").is_same_domain(&remote("https://example.com")));
        assert!(remote("http://example.com:8080").is_same_domain(&remote("http://example.com")));
        assert!(!remote("https://example.com").is_same_domain(&remote("https://sub.example.com")));
    }

    #[test]
    fn same_domain_matches_ip_literals_exactly() {
        assert!(remote("http://127.0.0.1").is_same_domain(&remote("http://127.0.0.1:80")));
        assert!(!remote("http://127.0.0.1").is_same_domain(&remote("http://127.0.0.2")));
        assert!(remote("http://[::1]").is_same_domain(&remote("http://[0::1]")));
        assert!(!remote("http://[::1]").is_same_domain(&remote("http://[::2]")));
    }

    #[test]
    fn same_domain_for_local_and_application_origins() {
        assert!(local_file().is_same_domain(&local_file()));
        assert!(local_net().is_same_domain(&local_net()));
        assert!(trusted().is_same_domain(&trusted()));
        assert!(app().is_same_domain(&app()));
        assert!(!local_file().is_same_domain(&local_net()));
        assert!(!local_net().is_same_domain(&trusted()));
        assert!(!local_file().is_same_domain(&remote("http://example.com")));
        assert!(!ContentOrigin::Other.is_same_domain(&ContentOrigin::Other));
    }

    #[test]
    fn permissions_allow_exact_literal_only() {
        let permissions = perms(&[("Example.COM", false)]);
        assert!(permissions.allows_host("example.com", false));
        assert!(!permissions.allows_host("www.example.com", false));
        assert!(!permissions.allows_host("example.com", true));
    }

    #[test]
    fn permissions_reject_non_global_wildcards() {
        let permissions = perms(&[("*.example.com", false), ("exa*ple.com", false)]);
        assert!(!permissions.allows_host("example.com", false));
        assert!(!permissions.allows_host("exa*ple.com", false));
        assert!(!permissions.allows_wildcard(false));
    }

    #[test]
    fn permissions_reject_bare_host_with_port() {
        let permissions = perms(&[
            ("example.com:8080", false),
            ("127.0.0.1:80", false),
            ("http:8080", false),
        ]);
        assert!(permissions.domains.is_empty());
    }

    #[test]
    fn permissions_require_valid_ipv6_for_brackets() {
        let bracketed_domain = perms(&[("[example.com]", false)]);
        assert!(!bracketed_domain.allows_host("example.com", false));

        let ipv6 = perms(&[("[0::1]", false), ("::2", false), ("FE80::1", false)]);
        assert!(ipv6.allows_host("::1", false));
        assert!(ipv6.allows_host("::2", false));
        assert!(ipv6.allows_host("fe80::1", false));
    }

    #[test]
    fn permissions_match_ascii_punycode_hosts() {
        let target = remote("https://target.example");
        let accessor = remote("https://xn--bcher-kva.example");
        for grant in [
            "XN--BCHER-KVA.EXAMPLE",
            "https://xn--bcher-kva.example:8443/path",
        ] {
            let permissions = perms(&[(grant, false)]);
            assert!(target.allows_accessor(&permissions, &accessor));
            assert!(!target.allows_accessor(&permissions, &remote("https://other.test")));
        }
    }

    #[test]
    fn permissions_reject_unicode_hosts_like_url_parser() {
        // The workspace's IDNA adapter intentionally supports ASCII only.
        let permissions = perms(&[("b\u{fc}cher.example", false)]);
        assert!(permissions.domains.is_empty());
        assert_eq!(remote("https://b\u{fc}cher.example"), ContentOrigin::Other);
    }

    #[test]
    fn permissions_normalize_numeric_address_like_url_hosts() {
        let target = remote("https://target.example");
        for (grant, url) in [("123", "https://123"), ("127.0.0.1", "https://127.0.0.1")] {
            assert!(target.allows_accessor(&perms(&[(grant, false)]), &remote(url)));
        }
    }

    #[test]
    fn permissions_reject_wildcards_decoded_by_host_parser() {
        let permissions = perms(&[("%2A.example.com", false), ("https://%2A", true)]);
        assert!(permissions.domains.is_empty());
        assert!(permissions.insecure_domains.is_empty());
        assert!(!permissions.allows_wildcard(false));
        assert_eq!(remote("https://%2A.example.com"), ContentOrigin::Other);
    }

    #[test]
    fn permissions_extract_host_from_full_url() {
        let permissions = perms(&[("https://Example.com:8443/Path/With/*/wild", false)]);
        assert!(permissions.allows_host("example.com", false));
        assert!(!permissions.allows_host("example.com", true));
    }

    #[test]
    fn permissions_global_wildcard_is_exact() {
        assert!(!perms(&[(" * ", false)]).allows_wildcard(false));
        assert!(!perms(&[("**", false)]).allows_wildcard(false));

        let secure = perms(&[("*", false)]);
        assert!(secure.allows_wildcard(false));
        assert!(!secure.allows_wildcard(true));

        let insecure = perms(&[("*", true)]);
        assert!(insecure.allows_wildcard(false));
        assert!(insecure.allows_wildcard(true));
    }

    #[test]
    fn insecure_grant_is_a_superset() {
        let permissions = perms(&[("example.com", true)]);
        assert!(permissions.allows_host("example.com", false));
        assert!(permissions.allows_host("example.com", true));
        assert!(!permissions.allows_host("other.com", true));
    }

    #[test]
    fn permissions_instances_are_isolated() {
        let empty = DomainPermissions::default();
        let mut granted = DomainPermissions::default();
        granted.allow("example.com", false);

        let target = remote("https://example.com");
        let accessor = remote("http://accessor.com");

        assert!(!target.allows_accessor(&empty, &accessor));
        assert!(!target.allows_accessor(&empty, &remote("http://example.com:8080")));

        assert!(granted.allows_host("example.com", false));
        assert!(!empty.allows_host("example.com", false));
    }

    #[test]
    fn remote_same_origin_always_allowed() {
        let target = remote("https://example.com/app.swf");
        let accessor = remote("https://example.com/other.swf");
        assert!(target.allows_accessor(&DomainPermissions::default(), &accessor));
    }

    #[test]
    fn remote_cross_domain_requires_explicit_grant() {
        let target = remote("https://target.com");
        let mut permissions = DomainPermissions::default();
        assert!(!target.allows_accessor(&permissions, &remote("https://accessor.com")));

        permissions.allow("accessor.com", false);
        assert!(target.allows_accessor(&permissions, &remote("https://accessor.com")));
        assert!(!target.allows_accessor(&permissions, &remote("https://evil.com")));
    }

    #[test]
    fn https_target_from_http_accessor_requires_insecure_grant() {
        let target = remote("https://target.com");
        let accessor = remote("http://accessor.com");

        assert!(!target.allows_accessor(&perms(&[("accessor.com", false)]), &accessor));
        assert!(target.allows_accessor(&perms(&[("accessor.com", true)]), &accessor));
    }

    #[test]
    fn http_target_from_https_accessor_same_host_ignores_ports() {
        let target = remote("http://target.com:8080");
        let accessor = remote("https://target.com:8443");
        let permissions = DomainPermissions::default();
        assert!(target.allows_accessor(&permissions, &accessor));
        assert!(!accessor.allows_accessor(&permissions, &target));
    }

    #[test]
    fn http_fast_path_only_applies_to_http_targets() {
        // `ftp` is not `http`, so the same-host HTTPS accessor still needs a
        // grant even though the target is not HTTPS.
        let target = remote("ftp://target.com");
        let accessor = remote("https://target.com");
        assert!(!target.allows_accessor(&DomainPermissions::default(), &accessor));
        assert!(target.allows_accessor(&perms(&[("target.com", false)]), &accessor));
    }

    #[test]
    fn local_with_file_is_isolated_from_untrusted_sandboxes() {
        let permissions = perms(&[("*", true)]);
        assert!(local_file().allows_accessor(&permissions, &local_file()));
        assert!(!local_file().allows_accessor(&permissions, &local_net()));
        assert!(!local_file().allows_accessor(&permissions, &app()));
        assert!(!local_file().allows_accessor(&permissions, &remote("http://a.com")));

        // Only a trusted accessor may reach local-with-file content.
        assert!(local_file().allows_accessor(&permissions, &trusted()));
        assert!(!trusted().allows_accessor(&permissions, &local_file()));
        assert!(!app().allows_accessor(&permissions, &local_file()));
        assert!(!local_net().allows_accessor(&permissions, &local_file()));
        assert!(!remote("https://a.com").allows_accessor(&permissions, &local_file()));
    }

    #[test]
    fn trusted_accessor_reaches_local_and_remote_content() {
        let permissions = DomainPermissions::default();
        assert!(local_net().allows_accessor(&permissions, &trusted()));
        assert!(local_file().allows_accessor(&permissions, &trusted()));
        assert!(remote("https://a.com").allows_accessor(&permissions, &trusted()));
        assert!(remote("http://a.com").allows_accessor(&permissions, &trusted()));
        assert!(!app().allows_accessor(&permissions, &trusted()));
        assert!(!ContentOrigin::Other.allows_accessor(&permissions, &trusted()));
    }

    #[test]
    fn remote_to_trusted_uses_explicit_grant() {
        let permissions = DomainPermissions::default();
        assert!(!trusted().allows_accessor(&permissions, &remote("https://a.com")));
        assert!(trusted().allows_accessor(&perms(&[("a.com", false)]), &remote("https://a.com")));
        assert!(!trusted().allows_accessor(&perms(&[("b.com", false)]), &remote("https://a.com")));
    }

    #[test]
    fn manually_built_remote_origin_matches_case_insensitively() {
        // Origins built by hand (as opposed to `from_url`) keep the host as
        // given; grants must still match ASCII case-insensitively.
        let target = ContentOrigin::Remote {
            scheme: "https".into(),
            host: "Target.com".into(),
        };
        let accessor = ContentOrigin::Remote {
            scheme: "https".into(),
            host: "Accessor.COM".into(),
        };

        assert!(target.is_same_domain(&remote("https://target.com")));
        assert!(accessor.is_same_domain(&remote("https://accessor.com")));
        assert!(target.allows_accessor(&perms(&[("accessor.com", false)]), &accessor));
        assert!(trusted().allows_accessor(&perms(&[("accessor.com", false)]), &accessor));
        assert!(!target.allows_accessor(&perms(&[("other.com", false)]), &accessor));
    }

    #[test]
    fn local_network_to_remote_requires_global_wildcard() {
        let http_target = remote("http://target.com");
        let https_target = remote("https://target.com");
        let accessor = local_net();

        assert!(!http_target.allows_accessor(&DomainPermissions::default(), &accessor));
        assert!(!http_target.allows_accessor(&perms(&[("target.com", true)]), &accessor));

        assert!(http_target.allows_accessor(&perms(&[("*", false)]), &accessor));
        assert!(https_target.allows_accessor(&perms(&[("*", true)]), &accessor));
        assert!(!https_target.allows_accessor(&perms(&[("*", false)]), &accessor));
    }

    #[test]
    fn remote_to_local_network_is_denied() {
        for accessor in [remote("http://a.com"), remote("https://a.com")] {
            assert!(!local_net().allows_accessor(&perms(&[("*", true)]), &accessor));
            assert!(!local_net().allows_accessor(&DomainPermissions::default(), &accessor));
        }
    }

    #[test]
    fn application_is_only_same_class() {
        let permissions = perms(&[("*", true)]);
        assert!(app().allows_accessor(&permissions, &app()));
        assert!(!app().allows_accessor(&permissions, &trusted()));
        assert!(!app().allows_accessor(&permissions, &local_net()));
        assert!(!trusted().allows_accessor(&permissions, &app()));
        assert!(!remote("https://a.com").allows_accessor(&permissions, &app()));
        assert!(!app().allows_accessor(&permissions, &remote("https://a.com")));
    }

    #[test]
    fn hostless_origins_are_denied_in_both_directions() {
        let permissions = perms(&[("*", true)]);
        assert!(!ContentOrigin::Other.allows_accessor(&permissions, &remote("https://a.com")));
        assert!(!remote("https://a.com").allows_accessor(&permissions, &ContentOrigin::Other));
        assert!(!ContentOrigin::Other.allows_accessor(&permissions, &ContentOrigin::Other));
    }

    #[test]
    fn same_local_sandboxes_are_allowed_without_grants() {
        let permissions = DomainPermissions::default();
        assert!(local_file().allows_accessor(&permissions, &local_file()));
        assert!(local_net().allows_accessor(&permissions, &local_net()));
        assert!(trusted().allows_accessor(&permissions, &trusted()));
        assert!(app().allows_accessor(&permissions, &app()));
    }

    #[test]
    fn access_direction_is_not_symmetric() {
        assert!(local_net().allows_accessor(&DomainPermissions::default(), &trusted()));

        let no_grants = DomainPermissions::default();
        assert!(!trusted().allows_accessor(&no_grants, &remote("https://a.com")));
        assert!(trusted().allows_accessor(&perms(&[("a.com", false)]), &remote("https://a.com")));

        // Trusted access to local-with-file needs no grant. A wildcard on
        // trusted content still cannot grant access to local-with-file.
        assert!(local_file().allows_accessor(&no_grants, &trusted()));
        assert!(!trusted().allows_accessor(&perms(&[("*", true)]), &local_file()));
    }

    #[test]
    fn nested_loads_respect_each_target() {
        // A trusted movie can load a local-with-networking movie; the nested
        // movie's own origin then governs what it may access.
        let trusted_permissions = DomainPermissions::default();
        assert!(local_net().allows_accessor(&trusted_permissions, &trusted()));

        let nested = local_net();
        let wildcard = perms(&[("*", true)]);
        assert!(remote("https://cdn.com").allows_accessor(&wildcard, &nested));
        assert!(!remote("https://cdn.com").allows_accessor(&DomainPermissions::default(), &nested));

        let remote_target = remote("https://cdn.com");
        let remote_accessor = remote("https://other.com");
        assert!(!remote_target.allows_accessor(&DomainPermissions::default(), &remote_accessor));
        assert!(remote_target.allows_accessor(&wildcard, &remote_accessor));
    }
}
