# Third-party notices

This project is licensed under AGPL-3.0-only (see `LICENSE`). It includes or derives from the following third-party
material.

## townjump

- Upstream: https://github.com/mesh-town/townjump (a Rust port of Holesail 2.4.4)
- License: AGPL-3.0-only
- Used as a git dependency, pinned by revision in `core/Cargo.toml`. The crates are `townjump-dht`,
  `townjump-dht-peeroxide`, `townjump-keys`, `townjump-pipe`, `townjump-logger`, `peeroxide-dht` and `libudx`.
  `townjump-lan` comes with them.
- The notices of `townjump` itself are in its repository.

## peeroxide-dht and libudx (through townjump)

- Upstream: https://github.com/Rightbracket/peeroxide; our modified copy lives in the townjump repository under
  `fork/peeroxide/`.
- License: `MIT OR Apache-2.0` (texts in `fork/peeroxide/LICENSE-MIT` and `fork/peeroxide/LICENSE-APACHE` there).

## hyper-cmd-lib-net 1.1.2 (through townjump)

- Upstream: https://github.com/holesail/hyper-cmd-lib-net
- License: Apache-2.0
- The `townjump-pipe` crate is a Rust rewrite of this JavaScript package, with changes. The `NOTICE` file of the package:

    Copyright 2025 LIVEPORT P2P SOLUTIONS LTD.

    Licensed under the Apache License, Version 2.0 (the "License");
    you may not use this file except in compliance with the License.
    You may obtain a copy of the License at

        http://www.apache.org/licenses/LICENSE-2.0

    Unless required by applicable law or agreed to in writing, software
    distributed under the License is distributed on an "AS IS" BASIS,
    WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
    See the License for the specific language governing permissions and
    limitations under the License.

## z32 1.1.0 (through townjump)

- Upstream: https://github.com/mafintosh/z32
- License: MIT, Copyright (c) 2022 Mathias Buus. The text is in "MIT License" below.
- The z-base-32 module of the `townjump-keys` crate is based on this JavaScript package.

## EFF Large Wordlist for Passphrases

- Source: https://www.eff.org/dice, © Electronic Frontier Foundation
- License: Creative Commons Attribution 3.0 United States (CC BY 3.0 US), https://creativecommons.org/licenses/by/3.0/us/
- The words of `core/members/wordlist/eff_large_wordlist.txt` are embedded in compressed form, in the same order and without the dice numbers; details are in `core/members/wordlist/NOTICE.md`.

## Vue 3.5.43

- Upstream: https://github.com/vuejs/core
- License: MIT, Copyright (c) 2018-present, Yuxi (Evan) You. The text is in "MIT License" below.
- Built into the management page bundle `core/web_gui/ui/bundle/app.js` (sources in `core/web_gui/ui/vue`; the Vue runtime is the only runtime
  dependency of the page).

## ZXing core 3.5.4

- Upstream: https://github.com/zxing/zxing
- License: Apache-2.0
- Built into the Android app (decoding a QR code photo).
- The `NOTICE` file of ZXing says this about the code that its core takes from Barcode4J:

    Barcode4J
    Copyright 2002-2010 Jeremias Märki
    Copyright 2005-2006 Dietmar Bürkle

    Portions of this software were contributed under section 5 of the
    Apache License. Contributors are listed under:
    http://barcode4j.sourceforge.net/contributors.html

## Rust standard library

- Upstream: https://github.com/rust-lang/rust
- License: `MIT OR Apache-2.0`, Copyright The Rust Project Developers. The Unicode tables in `library/core/src/unicode`
  are under `Unicode-3.0`, Copyright 1991-2024 Unicode, Inc.
- Built into every program of this project. The Rust toolchain includes the notices of the library and of the crates in
  it, in the file `share/doc/rust/COPYRIGHT-library.html`.

## musl

- Upstream: https://musl.libc.org/
- License: MIT, Copyright © 2005-2020 Rich Felker, et al. The text is in "MIT License" below.
- Built into the static Linux programs, which include the router packages. The list of authors and of the parts from
  other projects is in the file `COPYRIGHT` of the musl sources.
- The ARM version of `memcpy` in musl has its own license, which applies to the ARMv7 programs:

    Copyright (C) 2008 The Android Open Source Project
    All rights reserved.

    Redistribution and use in source and binary forms, with or without
    modification, are permitted provided that the following conditions
    are met:
     * Redistributions of source code must retain the above copyright
       notice, this list of conditions and the following disclaimer.
     * Redistributions in binary form must reproduce the above copyright
       notice, this list of conditions and the following disclaimer in
       the documentation and/or other materials provided with the
       distribution.

    THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
    "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
    LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS
    FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE
    COPYRIGHT OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT,
    INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING,
    BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS
    OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED
    AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY,
    OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT
    OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF
    SUCH DAMAGE.

## WebView2 loader 1.0.3800.47

- Upstream: https://www.nuget.org/packages/Microsoft.Web.WebView2
- Built into the window program for Windows, through the crate `webview2-com-sys`.
- License: BSD-3-Clause, quoted in full:

    Copyright (C) Microsoft Corporation. All rights reserved.

    Redistribution and use in source and binary forms, with or without
    modification, are permitted provided that the following conditions are
    met:

       * Redistributions of source code must retain the above copyright
    notice, this list of conditions and the following disclaimer.
       * Redistributions in binary form must reproduce the above
    copyright notice, this list of conditions and the following disclaimer
    in the documentation and/or other materials provided with the
    distribution.
       * The name of Microsoft Corporation, or the names of its contributors
    may not be used to endorse or promote products derived from this
    software without specific prior written permission.

    THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
    "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
    LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
    A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
    OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
    SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
    LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
    DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
    THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
    (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
    OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

## Rust dependencies

Rust dependencies in `Cargo.lock` are distributed under their own licenses, listed in each package's metadata
(`cargo metadata`). Most are `MIT`, `Apache-2.0` or both. Dependencies under other licenses:

| License | Crates |
|---|---|
| `MPL-2.0` | `option-ext` |
| `GPL-3.0-or-later` | `socks5-impl` (comes with `tun2proxy`, only in the builds with the virtual network mode and in the Android app; section 13 of GPL-3.0 and of AGPL-3.0 permits this combination) |
| `WTFPL` | `tun` |
| `CDLA-Permissive-2.0` | `webpki-roots` |
| `Unicode-3.0` | the `icu_*` crates, `litemap`, `potential_utf`, `tinystr`, `writeable`, `yoke`, `yoke-derive`, `zerofrom`, `zerofrom-derive`, `zerotrie`, `zerovec`, `zerovec-derive` |
| `Apache-2.0 AND ISC` | `ring` |
| `ISC` | `libloading`, `rustls-webpki`, `untrusted` |
| `BSD-3-Clause` | `curve25519-dalek`, `ed25519-dalek`, `subtle` |
| `BSD-2-Clause` | `spez` |
| `Zlib` | `foldhash`, `zlib-rs` |
| `Apache-2.0 AND MIT` | `dpi` |
| `Apache-2.0 WITH LLVM-exception` | `target-lexicon` |
| `AGPL-3.0-only` | `townjump-dht`, `townjump-dht-peeroxide`, `townjump-keys`, `townjump-lan`, `townjump-pipe`, `townjump-logger` (see "townjump" above) |
| `Unlicense` | `ksni` |
| `MIT AND BSD-3-Clause` | `matchit` |
| `(MIT OR Apache-2.0) AND Unicode-3.0` | `unicode-ident` |

## tun2proxy udpgw protocol

- Upstream: https://github.com/tun2proxy/tun2proxy
- License: MIT, Copyright (c) @ssrlive, B. Blechschmidt and contributors. The text is in "MIT License" below.
- The frame layout and flags of the UDP gateway served by the exit (`core/exit/udpgw/`) follow the `udpgw` client and
  server of tun2proxy 0.8.6.
- The Android app also includes the whole library, unmodified.
- The builds with the virtual network mode include our modified copy (`third_party/tun2proxy/`).

## Wintun

- Upstream: https://www.wintun.net/
- Copyright WireGuard LLC. The Windows packages (the zip archive and the installer) carry the prebuilt `wintun.dll`
  of release 0.14.1 (amd64), unmodified, next to `meshtown.exe`; the program loads it for the virtual network mode and uses it
  only through the API in `wintun.h`.
- License: the "Prebuilt Binaries License" that comes with the release, quoted in full:

    Prebuilt Binaries License
    -------------------------

    1. DEFINITIONS. "Software" means the precise contents of the "wintun.dll"
       files that are included in the .zip file that contains this document as
       downloaded from wintun.net/builds.

    2. LICENSE GRANT. WireGuard LLC grants to you a non-exclusive and
       non-transferable right to use Software for lawful purposes under certain
       obligations and limited rights as set forth in this agreement.

    3. RESTRICTIONS. Software is owned and copyrighted by WireGuard LLC. It is
       licensed, not sold. Title to Software and all associated intellectual
       property rights are retained by WireGuard. You must not:
       a. reverse engineer, decompile, disassemble, extract from, or otherwise
          modify the Software;
       b. modify or create derivative work based upon Software in whole or in
          parts, except insofar as only the API interfaces of the "wintun.h" file
          distributed alongside the Software (the "Permitted API") are used;
       c. remove any proprietary notices, labels, or copyrights from the Software;
       d. resell, redistribute, lease, rent, transfer, sublicense, or otherwise
          transfer rights of the Software without the prior written consent of
          WireGuard LLC, except insofar as the Software is distributed alongside
          other software that uses the Software only via the Permitted API;
       e. use the name of WireGuard LLC, the WireGuard project, the Wintun
          project, or the names of its contributors to endorse or promote products
          derived from the Software without specific prior written consent.

    4. LIMITED WARRANTY. THE SOFTWARE IS PROVIDED "AS IS" AND WITHOUT WARRANTY OF
       ANY KIND. WIREGUARD LLC HEREBY EXCLUDES AND DISCLAIMS ALL IMPLIED OR
       STATUTORY WARRANTIES, INCLUDING ANY WARRANTIES OF MERCHANTABILITY, FITNESS
       FOR A PARTICULAR PURPOSE, QUALITY, NON-INFRINGEMENT, TITLE, RESULTS,
       EFFORTS, OR QUIET ENJOYMENT. THERE IS NO WARRANTY THAT THE PRODUCT WILL BE
       ERROR-FREE OR WILL FUNCTION WITHOUT INTERRUPTION. YOU ASSUME THE ENTIRE
       RISK FOR THE RESULTS OBTAINED USING THE PRODUCT. TO THE EXTENT THAT
       WIREGUARD LLC MAY NOT DISCLAIM ANY WARRANTY AS A MATTER OF APPLICABLE LAW,
       THE SCOPE AND DURATION OF SUCH WARRANTY WILL BE THE MINIMUM PERMITTED UNDER
       SUCH LAW. ALL EXPRESS OR IMPLIED CONDITIONS, REPRESENTATIONS AND
       WARRANTIES, INCLUDING ANY IMPLIED WARRANTY OF MERCHANTABILITY, FITNESS FOR
       A PARTICULAR PURPOSE OR NON-INFRINGEMENT ARE DISCLAIMED, EXCEPT TO THE
       EXTENT THAT THESE DISCLAIMERS ARE HELD TO BE LEGALLY INVALID.

    5. LIMITATION OF LIABILITY. To the extent not prohibited by law, in no event
       WireGuard LLC or any third-party-developer will be liable for any lost
       revenue, profit or data or for special, indirect, consequential, incidental
       or punitive damages, however caused regardless of the theory of liability,
       arising out of or related to the use of or inability to use Software, even
       if WireGuard LLC has been advised of the possibility of such damages.
       Solely you are responsible for determining the appropriateness of using
       Software and accept full responsibility for all risks associated with its
       exercise of rights under this agreement, including but not limited to the
       risks and costs of program errors, compliance with applicable laws, damage
       to or loss of data, programs or equipment, and unavailability or
       interruption of operations. The foregoing limitations will apply even if
       the above stated warranty fails of its essential purpose. You acknowledge,
       that it is in the nature of software that software is complex and not
       completely free of errors. In no event shall WireGuard LLC or any
       third-party-developer be liable to you under any theory for any damages
       suffered by you or any user of Software or for any special, incidental,
       indirect, consequential or similar damages (including without limitation
       damages for loss of business profits, business interruption, loss of
       business information or any other pecuniary loss) arising out of the use or
       inability to use Software, even if WireGuard LLC has been advised of the
       possibility of such damages and regardless of the legal or quitable theory
       (contract, tort, or otherwise) upon which the claim is based.

    6. TERMINATION. This agreement is affected until terminated. You may
       terminate this agreement at any time. This agreement will terminate
       immediately without notice from WireGuard LLC if you fail to comply with
       the terms and conditions of this agreement. Upon termination, you must
       delete Software and all copies of Software and cease all forms of
       distribution of Software.

    7. SEVERABILITY. If any provision of this agreement is held to be
       unenforceable, this agreement will remain in effect with the provision
       omitted, unless omission would frustrate the intent of the parties, in
       which case this agreement will immediately terminate.

    8. RESERVATION OF RIGHTS. All rights not expressly granted in this agreement
       are reserved by WireGuard LLC. For example, WireGuard LLC reserves the
       right at any time to cease development of Software, to alter distribution
       details, features, specifications, capabilities, functions, licensing
       terms, release dates, APIs, ABIs, general availability, or other
       characteristics of the Software.

## MIT License

This text applies to each part above that refers to it, with the copyright line of that part.

    Permission is hereby granted, free of charge, to any person obtaining a copy
    of this software and associated documentation files (the "Software"), to deal
    in the Software without restriction, including without limitation the rights
    to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
    copies of the Software, and to permit persons to whom the Software is
    furnished to do so, subject to the following conditions:

    The above copyright notice and this permission notice shall be included in
    all copies or substantial portions of the Software.

    THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
    IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
    FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
    AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
    LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
    OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
    THE SOFTWARE.
