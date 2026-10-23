# Notes on object ownership
- In the notes T is a type, a is a variable.

## Type definitions
- To define as a Copy, type must have an attribute above the type definition:
  - ` #[derive(Clone, Copy)] `
- In order for Copy to be defined, then all fields in the type must be Copy also.

## Parameters on functions

| Parameter definition | Caller | Note |
|---|---|---|
|`a: T` (not copy) | `f(x)` | This is a move.  Caller loses ownership. |
|`a: T` (Copy) | `f(x)` | This is a non-mutable copy.  Caller retains ownership. |
|`mut a: T` (not copy) | `f(x)` | This is a move.  Caller loses ownership. Callee may modify. |
|`mut a: T` (Copy) | `f(x)` | This is a mutable copy.  Caller retains ownership. Callee may modify but modifications are not carried back to caller. |
|`a: &T` | `f(&x)` | This is a shared, read-only borrow.  Copy has no role.  Caller retains ownership.  Multiple readers may have simultaneous borrows. |
|`a: &mut T` | `f(&mut x)` | Exclusive borrow.  Copy has no role.  Caller retains ownership but may not access whilst Callee has it in scope. `x` must be declared as `let mut x`.|
|`a: T` (not copy) | `f(x.clone())` | Passes a clone of `x`.  This is a work around on a move. |



# Building and Testing
- `cargo test` - This rebuilds everything (that changed) and runs all tests
- `cargo test casualties` - Same as above but reruns tests which contains `casualties` in the name.
- `cargo test -- --nocapture` - See the output from passing tests.  Normally hidden by default.
- `cargo fmt` - Run format check and makes changes.
  - Add `--check` to flag but not modify.
- `cargo clippy --all-targets` - Run linter on code.  `--all-targets` checks dev as well as test code.  No file changing.
- `cargo clean` - Same as build clean in VS.
