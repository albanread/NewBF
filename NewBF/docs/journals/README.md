# Engineering Journal

A running lab notebook for NewBF. Commits record **what** changed; this records
the **why** — the reasoning behind decisions, the dead ends, the bugs and how we
chased them, the "aha" moments, and the constraints we discovered. The stuff
that's expensive to re-derive and invisible in a diff.

## Convention

- One file per work session, named `YYYY-MM-DD.md` (append a suffix if a day has
  more than one: `-2`, `-3`).
- Write for a future reader (often us) who has the code but not the context.
- Favour **why over what**: decisions + alternatives rejected + challenges +
  how they were solved + insights worth keeping. Skip blow-by-blow narration.
- Cross-reference commits by short hash and docs by name where useful.
- It's fine to be candid about risks taken and things still uncertain.

## Index

- [2026-05-31](2026-05-31.md) — Control-flow completion; the no-GC data-type
  model + GC escape-hatch direction; the value-struct layout sprint.
- [2026-12-11](2026-12-11.md) — N1: NewBF on POSIX (macOS arm64 first): mmap JIT
  + JITLink, POSIX stomp guard + signal crash dumps naming UAF sites, cc/zig AOT.
- [2026-12-11-2](2026-12-11-2.md) — N2: Wave 4 generic interfaces GI-T1…T5: Seam B,
  the mono `imethods` fill + dual link routing, mono dispatch, `is`/`as`, constraints.
- [2026-12-11-3](2026-12-11-3.md) — N3: generic classes on generic interfaces,
  arg-level generic-interface constraints, corlib `IEnumerator<T>`/`IEnumerable<T>`
  + `List<T> : IEnumerable<T>` + `foreach` through the interface.
- [2026-12-11-4](2026-12-11-4.md) — N4: bare field names + an unresolved-name
  diagnostic, destructors through interfaces (ClassVData `mDestroy`), named
  delegates + `event` (`+=`, invoke-all, `-=`), value-struct field destructors.
- [2026-12-11-5](2026-12-11-5.md) — N5: value-struct locals' destructors at
  scope exit, lazy `[Coroutine]` generators (IL-T0…T3), the flaky runtime test,
  comptime v2 (`[Comptime]` methods leave the reflected method set; marquees).
- [2026-12-11-6](2026-12-11-6.md) — N6: lazy generators with `if`/nested-loop
  yields, instance and generic generators; multi-declarator fields, static
  initializers before Main; generic delegates (`Action<T>`, `Func<…>`,
  `Predicate<T>`); `event == null`; corlib `Dictionary<K, V>`.
- [2026-12-11-7](2026-12-11-7.md) — N7: N6's open edges (generic static
  initializers, `Inner.sX`, statics in lambdas, `List<struct>`);
  GetHashCode/Equals, hashed Dictionary, HashSet; composite formatting,
  ToString/Parse, ReadLine; System.IO through the runtime seam.
- [2026-12-11-8](2026-12-11-8.md) — N8: target-typed bare `.Case`, keyword
  names as one diagnostic and parse errors failing `compile`, `Pt(1, 2)`,
  generic method type inference, `function` fields, non-constant field
  initializers; `docs/GUIDE.md`.
- [2026-12-11-13](2026-12-11-13.md) — N13: delegates callable by name, `[&]`
  captures, a real `Nullable<T>`, bare `.A` against payload/parameter enums,
  `scope S()` destructors, `s.this(…)`, nested generic types.
- [2026-12-11-18](2026-12-11-18.md) — N18: undef lint always names a line,
  indirect calls checked against their callee, struct/enum method refs,
  `=> M` to non-generic methods, `T[]` field deletes, generic tuple returns.
- [2026-12-11-19](2026-12-11-19.md) — N19: the signature check on NewBF's IR
  (run corpus 55 s → 45 s), no silent defaults for discarded expressions,
  `recv.M<T>()` on nested classes, `[Bitfield]`, `using static`, static
  auto-properties, target-typed property assignment.
- [2026-12-13-41](2026-12-13-41.md) — N41: threads, upstream's rules for characters,
  results and extensions, streams in memory, thirty ordinary programs, the
  design of members by project.
- [2026-12-13-42](2026-12-13-42.md) — N42: hidden members, order of fields,
  overloads of lambdas and literals, mixins' scopes, names in conditions and
  patterns, const parameters inferred, `DateTime`, `Environment`, Linq.
- [2026-12-14-47](2026-12-14-47.md) — N47: upstream's libraries and Beefy2D compile;
  projects found in workspaces above and in `NEWBF_LIBS`; which overload is
  nearer; `StaticHook`; encodings; constant tables; the IDE in a tenth of its time;
  `check`, with columns, of half-written programs too.
- [2026-12-14-48](2026-12-14-48.md) — N48: `newbf-driver lsp`, a language server:
  mistakes in two steps, names written down by the checker, renames that are checked.
- [2026-12-14-45](2026-12-14-45.md) — N45: the overload a value is for, values that
  do not convert, objects made in place, pointers in objects, static and generic
  methods of interfaces, enum constructors, constants as type arguments.
- [2026-12-14-44](2026-12-14-44.md) — N44: what has no value yet in local
  functions, constants without room, overloads of enums' and interfaces'
  methods, enums and numbers as interfaces, types nested in generic ones, C's
  `...`, `Guid`, `Lazy`, `StringStream`.
- [2026-12-11-20](2026-12-11-20.md) — N20: get-only auto-properties set in
  constructors, virtual properties and indexers, struct inheritance,
  constructor chains (were dropped), `[Union]` layouts, upstream `sizeof`/
  `alignof`/`strideof`, `float` literals, multi-index/`params` indexers,
  namespace-qualified statics.
