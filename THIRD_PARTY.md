# Third-party notices

`crates/poker-core/src/cards.rs` and `crates/poker-core/src/evaluate.rs` contain adapted card and five-card evaluation code from the Berkeley Pokerbots V1 contributors. The upstream `poker-utils` crate declares MIT in its Cargo manifest.

- [V1 cards.rs](https://github.com/Mathbookair/berkeley_pokerbots_v1/blob/85b70ffff6eb045b1ffe4c6ce4d532785bf4d2bd/poker-utils/src/cards.rs)
- [V1 hands.rs](https://github.com/Mathbookair/berkeley_pokerbots_v1/blob/85b70ffff6eb045b1ffe4c6ce4d532785bf4d2bd/poker-utils/src/hands.rs)
- [V1 crate manifest](https://github.com/Mathbookair/berkeley_pokerbots_v1/blob/85b70ffff6eb045b1ffe4c6ce4d532785bf4d2bd/poker-utils/Cargo.toml)

## MIT License

Copyright (c) Berkeley Pokerbots V1 contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.

## C++ starter dependency

The native starter builds against [nlohmann/json 3.12.0](https://github.com/nlohmann/json/tree/v3.12.0), distributed under the [MIT license](https://github.com/nlohmann/json/blob/v3.12.0/LICENSE.MIT). Its build script verifies the pinned header before compiling.
