# Bytecode format

Cortex serializes a compiled module to a portable `.cortexc` file. The format
is little-endian and versioned. `cortex build --emit bytecode` writes it;
`cortex run file.cortexc` reads and verifies it.

## Layout

```text
offset  size  field
0       8     magic: "CORTEX\0\0"
8       2     format version (currently 1)
10      ...   module payload
end-32  32    BLAKE3 checksum of all preceding bytes
```

A reader rejects a file shorter than the magic, a wrong magic, an unsupported
version, a checksum mismatch, truncated fields, trailing bytes or an invalid
`main` index.

## Module payload

```text
string   module name
u32      global count
string*  global names
u32      function count
function* functions
u32      main function index
```

A `string` is a `u32` byte length followed by UTF-8 bytes.

## Function

```text
string   name
u8       arity
u16      local slot count
u32      constant count
constant* constants
u32      instruction count
op*      instructions
u32      location count
u32*     packed source location per instruction
```

Each location packs the line in the low 20 bits and the 1-based column in the
next 20 bits. A legacy table that stores a bare line number still decodes with
column 1.

Constants are tagged:

| Tag | Kind | Payload |
| --- | --- | --- |
| 0 | integer | `i64` |
| 1 | float | `u64` IEEE-754 bits |
| 2 | string | length-prefixed UTF-8 |
| 3 | boolean | one byte |
| 4 | null | none |

Instructions are a one-byte opcode tag followed by little-endian operands
(`u16` or `u32` indexes, jump targets or small integers). The full tag table
lives in `crates/cortex-bytecode/src/op.rs`; the serializer and reader in
`module.rs` must change together when an opcode is added.

## Verification

Before execution, `verify` checks:

- every jump target is in range,
- stack effects never underflow and are consistent on every reachable path,
- constants, locals, globals and property indexes are valid,
- function arity fits the local slot count,
- `main` has arity zero and every path ends in `Return`,
- `TryBegin` targets `CatchValue` and `TryEnd` has an active handler,
- a protected path never drops below the handler's entry stack depth.

Verification is mandatory for deserialized modules. A failed check returns
`CTX204` diagnostics and the module is not executed.

## Compatibility

Format version 1 is the current on-disk contract. The project is pre-1.0, so
bytecode compatibility between minor releases is not yet guaranteed; rebuild
`.cortexc` files after upgrading. The language version and format version are
independent: a format bump is required for any change to the binary layout.
