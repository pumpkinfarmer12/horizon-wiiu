# Security

Please report security problems privately: on GitHub, **Security**, **Report a vulnerability**. Don't open a public
issue for them, and don't send real tokens or `account.dat` files; describe how to show the problem with test data.

Of most interest:

- anything that could reveal a player's sign-in (`account.rs`, `secure.rs`, `account.dat`),
- what a server can do to the console with what it sends (`net.rs`, `vendor/horizon/crates/horizon-protocol`),
- personal details that end up in logs or in builds.

Only the newest version is looked after. This is a hobby project, so answers can take a while.

If your own sign-in may have leaked: Options, Account, Sign Out in the app, then take the app's access away at
<https://microsoft.com/consent>.

Known limits: `account.dat` is encrypted with a key made from the console's serial number. That keeps it from being
used as it is on another console, but not from somebody who has the console or knows the number. The TLS code uses
[rustls-rustcrypto](https://github.com/RustCrypto/rustls-rustcrypto), whose authors warn against using it in
production.
