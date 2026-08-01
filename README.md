# abi-static-decode

Decode static ABI return data into typed values without pulling in a web3
library. Each type after the command consumes one 32-byte word, and padding is
checked before a value is printed.

```
cargo run -- uint256,address 0x000000000000000000000000000000000000000000000000000000000000002a0000000000000000000000001111111111111111111111111111111111111111
```

The example prints `42` followed by the address on its own line. Supported
types are `uint256`, `int256`, `address`, `bool`, and `bytes32`.

Exit codes: `0` success, `1` decode error, `2` usage error. Run the tests with
`cargo test`.
