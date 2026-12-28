;; Hello Notes logic: count_words(text) -> decimal string. Host API 1 ABI:
;; exports memory, keeper_alloc(len) -> ptr, and name(ptr, len) -> (ptr << 32 | len).
(module
  (memory (export "memory") 2)
  (global $next (mut i32) (i32.const 1024))
  (func $alloc (export "keeper_alloc") (param $len i32) (result i32)
    (local $p i32)
    (local.set $p (global.get $next))
    (global.set $next (i32.add (global.get $next) (local.get $len)))
    ;; Grow memory when the bump pointer passes the end.
    (if (i32.gt_u (global.get $next) (i32.mul (memory.size) (i32.const 65536)))
      (then (drop (memory.grow (i32.add (i32.div_u (local.get $len) (i32.const 65536)) (i32.const 1))))))
    (local.get $p))
  (func (export "count_words") (param $ptr i32) (param $len i32) (result i64)
    (local $i i32) (local $c i32) (local $in i32) (local $n i32) (local $out i32) (local $digits i32) (local $j i32)
    ;; Count transitions from space to non-space (ASCII whitespace).
    (block $done
      (loop $scan
        (br_if $done (i32.ge_u (local.get $i) (local.get $len)))
        (local.set $c (i32.load8_u (i32.add (local.get $ptr) (local.get $i))))
        (if (i32.or (i32.eq (local.get $c) (i32.const 32))
              (i32.and (i32.ge_u (local.get $c) (i32.const 9)) (i32.le_u (local.get $c) (i32.const 13))))
          (then (local.set $in (i32.const 0)))
          (else
            (if (i32.eqz (local.get $in)) (then (local.set $n (i32.add (local.get $n) (i32.const 1)))))
            (local.set $in (i32.const 1))))
        (local.set $i (i32.add (local.get $i) (i32.const 1)))
        (br $scan)))
    ;; Write the number in decimal, right to left, into a 10-byte buffer.
    (local.set $out (call $alloc (i32.const 10)))
    (local.set $j (i32.const 10))
    (loop $digit
      (local.set $j (i32.sub (local.get $j) (i32.const 1)))
      (i32.store8 (i32.add (local.get $out) (local.get $j))
        (i32.add (i32.const 48) (i32.rem_u (local.get $n) (i32.const 10))))
      (local.set $n (i32.div_u (local.get $n) (i32.const 10)))
      (local.set $digits (i32.add (local.get $digits) (i32.const 1)))
      (br_if $digit (i32.ne (local.get $n) (i32.const 0))))
    (i64.or
      (i64.shl (i64.extend_i32_u (i32.add (local.get $out) (local.get $j))) (i64.const 32))
      (i64.extend_i32_u (local.get $digits)))))
