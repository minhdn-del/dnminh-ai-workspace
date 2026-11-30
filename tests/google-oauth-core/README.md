# Google OAuth source tests

This crate compiles the production desktop and core Google OAuth modules, their
shared runtime configuration helper, and the production desktop token model.
Only logging and the application HTTP-client factory are replaced with local
test shims. HTTP regression tests call ephemeral loopback servers and use clearly
synthetic credentials; they never require a real Google account.

```sh
cargo test --locked --manifest-path tests/google-oauth-core/Cargo.toml
```

The full core crate is also checked by:

```sh
cargo test --locked -p cockpit-core --no-default-features modules::oauth -- --test-threads=1
```

These tests cover missing/custom configuration, client-identity changes requiring
reauthorization, optional installed-app secrets, safe errors, and existing token
refresh behavior. They do not claim that an arbitrary Google project has access
to the inherited specialized Antigravity scopes.
