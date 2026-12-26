;; Hostile effect. orp_render never returns.
(module
  (memory (export "memory") 1)
  (func (export "orp_abi_version") (result i32) (i32.const 1))
  (func (export "orp_init") (param i32) (result i32) (i32.const 16))
  (func (export "orp_render") (param i64 i32) (result i32)
    (loop $forever (br $forever))
    (unreachable)))
