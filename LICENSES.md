# Licences of the browser part

9space's tree takes only permissive code. The browser is the one exception the
user accepted: Servo and SpiderMonkey (mozjs) are MPL-2.0. The MPL is a
file-level copyleft: a changed MPL file stays MPL, our own new files may be
licensed as we choose. No GPL code anywhere in this part.

| What | Licence |
|---|---|
| our scripts (`fetch.sh`, `prepare.sh`, `build.sh`, `scripts/`), `webfs-rs/`, `compat/`, `pkgconfig/` | MIT (`LICENSE`) |
| `patches/servo/` (changes to Servo, and `ports/servoshot`, the study's headless embedder, in Servo's workspace) | MPL-2.0, as Servo |
| `patches/mozjs/` (changes to mozjs and SpiderMonkey) | MPL-2.0, as mozjs |
| the crate patches (`patches/crates/` here: stylo; the crates.io crates' in `toolchain/rust/patches/crates`) | the crate's own licence (below) |
| the sources themselves (`servo/`, `mozjs/`, `crates/`, the vendored crates) | their own; not in this repository, fetched from the archives of `sources.txt` and crates.io |

The patched crates:

| Crate | Licence |
|---|---|
| dlib 0.5.3, imsz 0.4.1, libsqlite3-sys 0.36.0 | MIT |
| inventory 0.3.25, ipc-channel 0.23.1, rustls-platform-verifier 0.7.1 | MIT OR Apache-2.0 |
| surfman 0.14.0 | MIT OR Apache-2.0 OR MPL-2.0 |
| mozangle 0.7.1 (ANGLE) | BSD-3-Clause |
| stylo (servo/stylo f1e7c6bb), webdriver 0.54.0, wr_glyph_rasterizer 0.70.1 | MPL-2.0 |

New files a patch adds are ours and say so in their header (e.g. libsqlite3-sys'
`sqlite3/plan9.c`, mozangle's `system_utils_plan9.cpp`); they take the licence of
the crate they are in.

The programs built from this part (servoshell, servoshot) are MPL-2.0 works linked
statically with permissive libraries of the tree (APE, Mesa, FreeType, fontconfig,
zlib); the MPL allows that ("Larger Work", MPL-2.0 section 3.3). Whoever ships them
must offer the MPL sources: `sources.txt`'s archives and `patches/`.
