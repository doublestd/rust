# doublestd

The features you'd expect Rust's standard library to have, but it doesn't. Small, no
dependencies, and each one either fills a gap in `std` or stands in for an API that is still
nightly-only.

| You'd expect `std` to have                      | What it actually gives you                             | doublestd                |
| ----------------------------------------------- | ------------------------------------------------------ | ------------------------ |
| `IpAddr::is_global`, to refuse internal targets | Unstable (nightly only), along with `is_shared` and co | [`net::is_global`] …     |
| Reading a `.env` file                           | `std::env::var`, and nothing that reads files          | [`env::read`], [`env::load`] |
| Parsing JSONC (`tsconfig.json`, VS Code config) | No JSON, and JSON parsers reject comments             | [`jsonc::strip`]         |

```toml
[dependencies]
doublestd = "0.1"
```

## `net`: is this address on the public internet?

`Ipv4Addr::is_global`, `is_shared`, `is_benchmarking`, `is_reserved`, and `Ipv6Addr::is_global`
and `is_documentation` are unstable. `doublestd::net` has them as functions with the same rules,
so an SSRF guard (a server that fetches URLs from users) can check where a hostname resolves:

```rust
use std::net::ToSocketAddrs;
use doublestd::net::is_global;

fn resolve_public(host: &str) -> std::io::Result<Vec<std::net::SocketAddr>> {
    let addrs: Vec<_> = (host, 443).to_socket_addrs()?.collect();
    // Check every address, and connect to these, not the hostname: a second lookup could
    // return a different answer (DNS rebinding).
    if addrs.iter().any(|addr| !is_global(addr.ip())) {
        return Err(std::io::Error::other("refusing a non-public address"));
    }
    Ok(addrs)
}
```

`is_global` is `false` for private, loopback, link-local, CGNAT (`100.64.0.0/10`), documentation,
benchmarking and reserved ranges, the cloud metadata address `169.254.169.254`, IPv6 unique-local
and link-local addresses, and IPv4-mapped IPv6 addresses (`::ffff:127.0.0.1`), like in `std`.

## `env`: `.env` files

```rust,no_run
// Read the variables without touching the process environment.
let vars = doublestd::env::read(".env")?;
let database_url = &vars["DATABASE_URL"];

// Or set them in the environment, like Node.js's process.loadEnvFile: variables that are
// already set keep their value.
// SAFETY: no other thread is running yet.
unsafe { doublestd::env::load(".env")? };
# Ok::<(), doublestd::env::Error>(())
```

`load` is `unsafe` because `std::env::set_var` is (since edition 2024): on Unix, another thread
reading the environment at the same time is undefined behaviour. Call it at the start of `main`,
before starting threads or an async runtime, or use `read` and pass the values along.

The file format is `dotenv`'s: `KEY=value`, `#` comments, an optional `export ` prefix, and
single, double or backtick quotes, which may span lines. Double quotes expand `\n`, `\r`, `\t`,
`\"` and `\\`. Unlike `dotenv`, a line that can't be read is an error with its line number
instead of being skipped, and so is a NUL character, which `set_var` would panic on.

## `jsonc`: comments and trailing commas

`jsonc::strip` turns JSONC into JSON for any parser:

```rust
let text = r#"{
    "compilerOptions": {
        "strict": true, // comments
        "paths": ["src",], /* and trailing commas */
    },
}"#;
let json = doublestd::jsonc::strip(text)?;
// let config: serde_json::Value = serde_json::from_str(&json)?;
# Ok::<(), doublestd::jsonc::UnterminatedComment>(())
```

Comments, trailing commas and a leading byte order mark are replaced with spaces byte for byte,
so the parser's error positions point at the right place in the original text. An unclosed `/*`
is an error rather than silently swallowing the rest of the file.

## If `std` adds it

doublestd fills gaps in `std`. When `std` stabilizes an API that does the same job (for example
`IpAddr::is_global`), the doublestd version may be deprecated and then removed in a later major
version, with the changelog pointing to the `std` replacement.

## License

[MIT](https://github.com/doublestd/rust/blob/main/LICENSE)

[`net::is_global`]: https://docs.rs/doublestd/latest/doublestd/net/fn.is_global.html
[`env::read`]: https://docs.rs/doublestd/latest/doublestd/env/fn.read.html
[`env::load`]: https://docs.rs/doublestd/latest/doublestd/env/fn.load.html
[`jsonc::strip`]: https://docs.rs/doublestd/latest/doublestd/jsonc/fn.strip.html
