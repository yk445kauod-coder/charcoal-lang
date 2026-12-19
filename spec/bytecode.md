# Cortex Bytecode (M1a)

The VM is a stack machine. A module contains a global-name table and a list of
function prototypes. `main` is one of those prototypes. Each prototype has its
own constant pool, code array, and line table.

## Container

`.cortexc` is little-endian and host-independent:

```
magic      8 bytes   "CORTEX\x00\x00\x00\x01"
version    u16       currently 3
name_len   u32       UTF-8 byte length
name       bytes
globals    u32 count, then each string as u32 length + UTF-8 bytes
functions  u32 count, then each prototype
main       u32       index into functions
checksum   32 bytes  BLAKE3 of everything above
```

A prototype is `name`, `arity` (u8), `variadic` (u8), `defaults` (u16 count,
each a 0 byte or a 1 byte followed by a constant), `locals` (u16), `constants`
(u32 count), `code` (u32 count), and `lines` (u32 count). Constants are tagged:
0 int (i64), 1 float (f64 bits), 2 string, 3 bool, 4 null.

The verifier runs before execution and after deserialization. It rejects stack
underflow, stack leftovers at `Return`, jumps outside the code, local indexes at
or above `locals`, constants at or above the pool, and a bad `main` index. A
malformed container or a failed verification is `CTX204`.

## Instructions

| Op | Stack effect |
| --- | --- |
| `Const(i)`, `Null`, `True`, `False` | push |
| `GetLocal(i)`, `GetGlobal(i)` | push |
| `SetLocal(i)`, `SetGlobal(i)` | pop |
| `Pop` | pop |
| `Dup` | push top |
| `Add`…`Ge` | pop 2, push 1 |
| `Neg`, `Not` | pop 1, push 1 |
| `Jump(t)` | none |
| `JumpIfFalse(t)`, `JumpIfTrue(t)` | pop 1 |
| `MakeFunction(i)` | push function value for prototype `i` |
| `Call(argc)` | pop `argc` args, pop callee, push result |
| `Return` | pop return value, leave frame |
| `MakeList(n)` | pop `n`, push list |
| `MakeDict(n)` | pop `2n` key/value pairs, push dict |
| `Index`, `SetIndex` | pop 2, push 1 / pop 3 |
| `GetProp(i)`, `SetProp(i)` | pop 1, push 1 / pop 2 |
| `Show` | pop 1 |
| `Input` | push one value (`null` if host has no input) |

`and`/`or` compile to jumps so they short-circuit. `repeat` and `for` use hidden
locals and the same jump instructions. Every function ends with an explicit
`Return`; the compiler inserts `Null, Return` when the source omits a return.
