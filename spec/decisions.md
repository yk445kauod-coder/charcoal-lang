# CharCoal 3.0 Decisions

## D-001: Rust core

The runtime, lexer, parser, compiler, verifier, VM, GC, CLI, and package manager
are implemented in Rust. Python 2.0 is an oracle, not a runtime dependency.

## D-002: M1a scope

M1a is the first shippable native slice: lexer, parser, resolver, bytecode,
verifier, GC-backed VM, core stdlib, CLI, standalone bytecode bundle, and
conformance harness. Classes, modules, async/await, fuzzy repair, and the full
2.0 compatibility suite are M1b. Packages/engine are M2; web is M3; robotics/AI
is M4; AOT and tooling are M5.

## D-003: M1a functions are not closures

A nested function declaration is rejected with `CHC204` in M1a. M1b adds
upvalues and closures with a separate verifier rule.

## D-004: `input` with no host input

If the host returns no line, `input` stores `null`. This keeps batch and
conformance runs deterministic and avoids blocking.

## D-005: Bytecode is the standalone launcher

M1a ships a self-extracting `charcoal` executable with appended `.coalc` bytes. AOT
compilation is M5 and is not claimed early.

## D-006: Arabic review

Youssef is the final reviewer for Arabic diagnostics and documentation. Until
review, Arabic text is functional but not release-final.
