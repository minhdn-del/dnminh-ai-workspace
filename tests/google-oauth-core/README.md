# Google OAuth source tests

This crate compiles the production desktop Google OAuth module, its runtime
configuration helper, and the production desktop token model.
Only logging and the application HTTP-client factory are replaced with local
test shims. HTTP regression tests call ephemeral loopback servers and use clearly
synthetic credentials; they never require a real Google account.

```sh
cargo test --locked --manifest-path tests/google-oauth-core/Cargo.toml
```

These tests cover missing/custom configuration, client-identity changes requiring
reauthorization, optional installed-app secrets, safe errors, and existing token
refresh behavior. They do not claim that an arbitrary Google project has access
to the inherited specialized Antigravity scopes.
