# A newcomer's guide to NewBF

NewBF compiles Beef with Rust and LLVM. This guide covers what Beef code it
runs today and what it does not do yet. Every example below is cut from a
program in `beef-tests/run-corpus/`. Each of those programs runs on every
`cargo test` under the JIT, and again ahead of time (AOT) to check that both
give the same result, so the examples cannot quietly go stale. The file name
is given with each example: read the whole program there.

## Running a program

```sh
cd NewBF
export LLVM_SYS_221_PREFIX=/opt/homebrew/opt/llvm@22
cargo build -j 8 --workspace --offline
./target/debug/newbf-driver compile prog.bf -o prog && ./prog; echo $?
```

Or run it under the JIT, with no object and no link (N27):

```sh
./target/debug/newbf-driver run prog.bf; echo $?
```

`Program.Main` returns an `int32` or an `int`, and that value becomes the exit
code (N38). `Main(String[] args)` gets what follows the program's name, or the
file with `run prog.bf a b`. A
corpus program states the value it should return in its first line, in the
form `// expect: N`.

**The rule NewBF keeps:** when it cannot compile a program correctly, it
reports an error with `file:line` and writes no output. A parse error, an
unresolved name or method, an ambiguous `.Case`, or a generic call it
cannot infer stops the compile. It never builds a binary from a partial
parse. If you get a wrong value, a dropped member or a link error with no
diagnostic, that is a bug: please add a corpus program that shows it.

**No undefined values.** Every compile runs an `undef` lint twice: over
NewBF's own IR after lowering, and over the LLVM IR after codegen, before
optimisation (under the JIT, over the functions the program reaches). A value NewBF could not compute used to become an LLVM
`undef`. Such a program could give the right answer on arm64 and a wrong
one on x86-64. Now it is an error that names the function and the line:

```
Prog.bf:12: error: undefined value reaches code: stored value is undef:i64 (in `Program.Main`)
```

`T x = ?;` (deliberately uninitialized) stores nothing and is not an error.

**No silent defaults.** An expression whose value is thrown away (an
expression statement, the body of a `void => expr`) and that NewBF could
not resolve is an error too (N19). Such a call used to build and simply
never run:

```
Prog.bf:5: error: cannot resolve `Make().Get<int32>(5)`: NewBF found no member, method or value for it (in `Program.Main`)
```

**Calls through a function pointer must match the callee.** A function
value is a bare pointer in NewBF's IR, so a callee built with a different
signature than its caller expects (a `void` lambda read for an `int`) would
read garbage. Every compile follows each function address through NewBF's
own IR (locals, `$Func` fields and copies, call arguments and results) to
the calls through a pointer, and refuses a call whose callee has another
signature, naming the caller and the callee (N19; it costs no measurable
time). `NEWBF_SIG_LINT=full` adds N18's slower LLVM-side form of the check,
which also sees through inlining. A debug build of NewBF also runs LLVM's
verifier over every module.

## Checking a program

`newbf-driver check FILE|DIR` tells the mistakes of a program and makes nothing
of it (N47): a line for each, sorted, and 1 as its exit code if one is an error.

```
prog.bf:3:11: error: cannot convert `String` to `int`
```

The numbers are the line and the column, in bytes from 1; `run`, `compile` and
`dump-ir` give them too. It is meant for an editor, and so for half-written
programs: what cannot be read is told (the first on each line; a missing `;` where
the text before it ends), and the rest is
checked as far as it was read. No `[Comptime]` method of such a program is run,
and if one would have written a part of it, only what cannot be read is told.

The check is done in a second process. A `[Comptime]` method that faults, or that
runs for more than 10 s, is one mistake at its place, and then the only one told.
In Rust it is `newbf_comptime::check(&[(name, text)])`, which is without that:
there such a method ends the caller.

`half_written` (in `tests/newbf-tests`) cuts the programs of a folder at many
points, takes single tokens out, and checks what is left.

## What `#if` knows

A file begins with the names that upstream's would have (N49). Nothing has to be
said for it: a program is a `Debug` build for the machine it is compiled on.

```beef
#if DEBUG && BF_PLATFORM_LINUX
	Console.WriteLine("a debug build for Linux");
#endif
```

**The compiler's**, of the target and of the code that is made:

| name | defined |
|---|---|
| `BF_PLATFORM_LINUX`, `_MACOS`, `_WINDOWS` (`_IOS`, `_ANDROID`, `_WASM`, `_NONE`) | the one of the target |
| `BF_MACHINE_X64`, `BF_MACHINE_AARCH64` (`_X86`, `_ARM`, `_WASM32`, `_WASM64`) | the one of the target |
| `BF_64_BIT` or `BF_32_BIT` | by the target |
| `BF_LITTLE_ENDIAN` | always |
| `BF_LARGE_STRINGS` | on 64 bits: a `String`'s length is an `int` of 64 |
| `BF_RUNTIME_CHECKS`, `BF_DYNAMIC_CAST_CHECK` | where indices and casts are checked (see "Index checks"): not in what `compile` makes |
| `BF_TEST_BUILD` | in a configuration of tests |
| `BF_DEPENDS_<PROJECT>` | in a project, for each that it depends on, through any number of steps: `BF_DEPENDS_CORLIB`, `BF_DEPENDS_MY_LIB` for `My-Lib` |

Not defined, as it would not be true: `BF_LARGE_COLLECTIONS` (a `Dictionary` and a
`HashSet` count in 32 bits), `BF_ENABLE_OBJECT_DEBUG_FLAGS`,
`BF_ALLOW_HOT_SWAPPING`, `BF_ENABLE_REALTIME_LEAK_CHECK`, `BF_DEBUG_ALLOC`,
`BF_HAS_VDATA_EXTENDER` (nothing here has those), and `BF_RUNTIME_DISABLE`,
`BF_RUNTIME_REDUCED`, `BF_REFLECT_MINIMAL` (the runtime is all there).

**The configuration's**: `DEBUG`, or `RELEASE`, or `TEST`, or `DEBUG` and
`PARANOID`, by the word that is in its name.

**A project's own**, from its `BeefProj.toml`; they hold in its files alone:

```toml
[Project]
ProcessorMacros = ["ALWAYS"]        # in each configuration

[Configs.Debug.Linux64]             # and macOS, Win64
PreprocessorMacros = [
	"DEBUG",                        # a list that is there has to say it itself
	"WITH_SOUND",
]
```

Where the list is there, if only `[]`, the configuration's names are not added.
The workspace's `BeefSpace.toml` has them for every project, in `[Workspace]` and
in `[Configs.Debug.Linux64]` (`PreprocessorMacros` both), and its
`ConfigSelections = {Lib = {Config = "Release"}}` chooses another configuration
for one project. `"!NAME"` takes a name away that came before it. In a test
build only the project that is started is in `Test`, the others are in `Debug`.
A name is the whole text, and a comma in it does not divide it: upstream's own
`"DEBUG,HASGIT"` is one name that nobody can ask for.

**The command line's** are for every file, and go before the subcommand or after
it, but before the file:

```sh
newbf-driver run -D WITH_SOUND prog.bf     # or -DWITH_SOUND; -D '!DEBUG' takes one away
newbf-driver compile --release MyGame      # --config Release
newbf-driver check --config Test MyGame
newbf-driver lsp -D WITH_SOUND
```

`--release` says which names there are, and that `run` does not check indices; the
code is optimised the same without it.

**A file's own** `#define` and `#undef` come first, hold from their line on, and
for that file alone. What a `[Comptime]` method writes begins anew: text that is
emitted into a type has the names of the project whose type it is, a
`Compiler.Mixin`'s those of the project that it is written in.

**Directives.** A condition has names, `true`, `false`, `!`, `&&`, `||` and
parentheses. One that cannot be read is an error, and so are an `#else`, `#elif`
or `#endif` without an `#if`, a directive that there is not (`#ifdef`), one that
is not the first on its line, and `#error`. `#warning` and an `#if` without an
`#endif` are warnings. In text that is left out nothing is looked at but `#if`
and its kin. A `\` at the end of a directive's line joins the next one to it.

**For another driver** there is `newbf_parser::names`. One that says nothing gets
a `Debug` build for `NEWBF_TARGET`, or for this machine. What else it makes it
says first, on the thread that compiles, before it looks for files:

```rust
use newbf_parser::names::{Build, set_build};
set_build(Build { target: triple, config: "Release".into(), defines: vec!["WITH_SOUND".into()] });
newbf_sema::set_bounds_checks(false);       // before the files are read, too
let w = newbf_sema::Workspace::of(dir)?;    // then `w.set()`, as before
```

`Workspace::set` says which names each file has, and `parse_file` and all that
reads after it ask for them by the file's number. A driver that has projects and no
`Workspace` says them after `set_projects`, with `names::set_names`.

## An editor's server

`newbf-driver lsp` is a language server (N48): it speaks the Language Server
Protocol over its standard input and output, and nothing else is needed. It ends
with the editor (`exit`, or the end of its input). In Rust it is
`newbf_lsp::serve()`. It knows nothing of any one editor.

**The program** of a file is what `run` would take: where the folder that the
editor opened has a `BeefSpace.toml`, its `StartupProject` with all that this
depends on, if the file is of it; else the project around the file; else the file
alone. `NEWBF_LIBS` is read as above. A file that is open is what the editor has
of it, not what the disc has.

| asked for | given |
|---|---|
| `publishDiagnostics` | mistakes, and warnings with them (those of the checks of memory too), for every file of the program; an empty list where they are gone |
| `hover` | what it is, as it is declared, with its type; the value of a constant; the `///` before it |
| `definition`, `declaration` | where it is declared: the corlib's too |
| `references`, `documentHighlight` | through the whole program: overrides and what implements them belong together |
| `completion`, `completionItem/resolve` | what can be written there, at most 200 |
| `signatureHelp` | all the overloads, the one that is meant, and the parameter |
| `documentSymbol`, `workspace/symbol` | a tree (or a flat list), and a search by parts of names |
| `prepareRename`, `rename` | every place, or an error that says why not |
| `semanticTokens/full` | what each name is |
| `codeAction` | `using X;` for a type that needs it; the members that a base or an interface asks for; the cases that a `switch` leaves out; a field, property, method, constructor or case that is used and is not there; which of two types of one name is meant; a `using` that nothing needs taken away |

- **What an editor has to know.** Positions are in UTF-16 units. Changes may be
  ranges or the whole text. `.` asks for a completion; `(` and `,` for a
  signature, `)` again while one is shown. Letters need no trigger: an editor asks
  at the first, and again while `isIncomplete` is set. `rename` gives versions
  (`documentChanges`) if the editor says that it knows them.
- **Mistakes come in two steps.** What the checker sees comes at once; what only
  the making of the program shows comes from a second process a little later (names
  in a method that nothing has are of these). The `[Comptime]` methods of a program are run only when a file
  is opened or saved, in that process, for 10 s at most.
- **Fixes** are asked for at the caret, or at a mistake's range. Where something
  is used that is not there, its type is what it is used as: `a.N = 3` makes an
  `int` field (or a property, the second fix), `int n = a.N + x` the type of `x`,
  `a.F(n, "s")` a method `F(int n, String p2)` giving what is wanted of it, or
  `void`; on a type that it was used on as a type (`A.F()`), `static`; `new T(…)` a
  constructor; `.C` or `E.C` a case. It goes before the type's `}`, in whatever
  file has it, and only where the editor was told of a mistake there. A `using` is
  taken away only where no name of the file is of its namespace and the program,
  made without it, has no more mistakes; and never a `using System…` in a file
  that names a type of the corlib, whose namespace NewBF does not keep.
- **The corlib** is in the compiler. The file that a definition is in is written,
  read-only, when it is asked for: to `newbf/corlib-…` in `$XDG_CACHE_HOME`, or in
  `~/.cache`. `NEWBF_CORLIB_DIR` names a folder that has the files already.
- **Completion** goes by parts: `gh` finds `GetHashCode`, `dstr` finds
  `DrawString`. Nothing that could not be written there (a private member, an
  instance's on a type) is offered, and nothing is where the type is not known.
- **A rename is refused** where it cannot be right: for a name of the corlib or one
  that overrides it, `Main`, a namespace, what the language calls by its name
  (`GetEnumerator`), one that would then mean another, and where it is not known
  of some place which name it has. A name that a program has in a string, or asks
  for by reflection or as the text of an enum's case, stays as it is.
- **What `#if` leaves out** is not there: no name in it is found, offered or
  renamed, and nothing in it is a mistake (N49). Each file has the names of its
  project, and what `lsp` got with `-D` and `--config`; a change of a
  `BeefProj.toml` or a `BeefSpace.toml` holds when it is saved.
- **Which files are one program**: those of the project whose `BeefProj.toml` is
  nearest above the file (and its workspace's). Where there is none, each file is
  a program of its own, unless the editor names folders in `initialize`'s
  `initializationOptions`, `{"programs": ["/path/to/folder"]}`: every Beef file
  under one of those is one program, as `newbf run FOLDER` takes it.
- **Names that it does not know**: those in text that `#if` leaves out, members
  that a `[Comptime]` method writes, and in generic code the members of a type that
  no constraint tells. It says nothing of them.

`editor_check` (in `tests/newbf-tests`) asks all this of every program of a folder:
each name for its declaration, names changed one at a time with the program run
after it, and completions in half-written programs.

## What works

**Console, strings, formatting** (`hello_console.bf`, `string_interp.bf`,
`string_format_parse.bf`):

```beef
String s = "Hello, world!";
Console.WriteLine(s);
int32 n = s.Length();
```

**Classes, structs, constructors, destructors, inheritance, virtuals,
interfaces, properties, indexers, operators.** See `ctor_*`, `dtor_chain`,
`virtual_poly`, `iface_*`, `auto_property`, `indexer` and
`operator_overload`. A value struct can be constructed by calling its type
name, as upstream allows (`struct_call_ctor.bf`):

```beef
Pt p = Pt(1, 2);
if (Dot(Pt(2, 3), Pt(4, 5)) != 23) { bad += 2; }
if (Pt(3, 4).Sum() != 7) { bad += 8; }
```

A field initializer runs when the object is constructed, even when it is not
a constant (`field_array_init.bf`):

```beef
class Grid {
	public int32[] mItems = new int32[3];
}
```

**Enums, simple and with payloads.** A bare `.Case` resolves against the
enum it is used as: a return type, the other side of `==`, a declared local
or an assignment target (`enum_dot_target.bf`, `intopt_match.bf`):

```beef
static Fe ErrOf(int32 c) {
	if (c == 1) { return .NotFound; }
	...
if (ErrOf(2) != .AccessDenied) { bad += 2; }
```

**Generics.** NewBF supports generic types (`List<T>`, `Dictionary<K, V>`,
`HashSet<T>`, `Result<T, E>`, and your own), generic interfaces with
constraints, and generic methods. Type arguments are inferred from the
arguments, as upstream does (`generic_infer.bf`, `list_generic.bf`):

```beef
static T Pick<T>(bool first, T a, T b) { return first ? a : b; }
if (Pick(true, 3, 4) != 3) { bad += 1; }
Swap(ref x, ref y);
double d = Util.Max(2.5, (double)x);
```

**Bitfields** (`bitfield_basic.bf`). Each `[Bitfield]` on a field adds a
property over some of its bits, laid out as upstream lays them out:

```beef
[Bitfield<uint8>(.Public, "A")]
[Bitfield<uint8>(.Public, .Bits(3), "B")]
[Bitfield<Level>(.Public, "C")]
public int32 mVal;
```

**Struct inheritance, `[Union]`, `sizeof`** (`struct_inherit.bf`,
`union_layout.bf`). `struct E : D` puts D's fields first and inherits its
methods; an `E` converts to a `D`. A `[Union]`'s own fields share one
offset, after its base's. `sizeof` leaves out tail padding, as upstream's
does (`sizeof` of `{int32, int8}` is 5); `strideof` keeps it:

```beef
[Union] struct UD : UC { public int16 mInt16; }
if (sizeof(UD) != 6 || alignof(UD) != 4 || strideof(UD) != 8) { bad |= 2; }
```

**Constructor chains** (`ctor_chain_explicit.bf`): `: base(args)` and `: this(args)`
run before the body. **Virtual properties and indexers** dispatch through the
vtable (`virtual_property.bf`); indexers take several indices or `params`
(`indexer_multi.bf`): `sa[3, 4, 5] = 9;`.

**`using static`, static properties** (`using_static.bf`,
`static_auto_property.bf`): `using static Tools.Counter;` makes
`Bump(2)` and `sCount` resolve; `static int P { get; set; }` and
`Type.P = v` work.

**Results, mixins, `Try!`** (`result_try_ok.bf`):

```beef
int32 a = Try!(MakeOk(40));
return .Ok(a + b);
```

**Lambdas, closures, function pointers, delegates, events.** See
`closure_*`, `lambda_*`, `function_pointer`, `generic_delegates` and
`event_*`. A `function` stored in a field can be called directly
(`field_fn_call.bf`):

```beef
public function int32(int32, int32) mOp;
o.mOp = Program.Add;
if (o.mOp(2, 3) != 5) { bad += 1; }
```

**Memory**: `new`/`delete`, `scope` (freed at the end of its block on every
exit path), `defer`, destructors on value structs. Tests run under a memory
guard that catches use-after-free and double free (`scope_*`,
`struct_local_dtor_*`, `defer_*`).

Since N9: extension field initializers run (`ext_field_init.bf`), a static
array of structs can be stored through (`static_struct_array.bf`), `=> Add`
is a method reference (`method_ref_arrow.bf`), constructors overload by
parameter type (`ctor_overload_types.bf`), `for (var (k, v) in d)`
decomposes entries (`foreach_tuple_dict.bf`), `case .Err(let e)` keeps the
enum of `Result<T, MyErr>` (`payload_binding_enum.bf`), and `a <=> b` works
on numbers (`spaceship_op.bf`).

Since N11: extension methods (`static int Sum(this Pt p)`, `this ref Pt`;
`extension_method_this.bf`), fixed-size arrays (`float[2] mF;`, `a.Count`,
`int[3][2] g = .((1, 2), (3, 4), (5, 6));`; `sized_array.bf`), `new .(5)` /
`scope .()` for a typed target (`new_dot_target.bf`), `struct Meters : int32`
(`struct_prim_backed.bf`), `obj.Prop++` and `base.Prop`
(`property_incdec_base.bf`), `a + (.)x` and `arr[(.)k]`
(`infer_cast_context.bf`), and `Math.Sqrt`/`Internal.MemSet`.

Since N12: field destructors (`int mA = 0 ~ Log(5);`, `~ delete _`,
`~ { … }`), which run after the destructor body, in reverse order, then the
base destructor (`field_dtor.bf`). Multi-dimensional arrays (`int32[,] g =
new int32[2, 3]; g[1, 2] = 7; g.GetLength(1)`, `new .[,]((0, 1), (2, 3))`;
`multi_dim_array.bf`). Methods on plain enums, including `mut` ones that
assign `this = (.)v` (`enum_methods.bf`). Initializer blocks `this { … }`
(`init_block.bf`). `new S()` / `scope S()` of a value struct give an `S*`,
and `S { mA = 2 }` works (`struct_new_ptr.bf`).

Since N13: an inline `delegate R(P)` local or parameter is callable by name
like a `function`; `scope [&] (a, b) => …` captures by reference; `ref`
params of a delegate type bind by address in the lambda; a `var` from a
local function that returns an `Action` is callable; `uint8(x)` is a cast
(`delegate_call_by_name.bf`). `T?` of a value type is a real
`Nullable<T>` with `HasValue`, `Value`, `TryGetValue`, `GetValueOrDefault`,
`??`, `??=`, `null`, lifted `==`/orderings/`+ - * & | ^`, and
`n case .Ok(let v)` (`nullable_value.bf`). `a?.F = v` skips when `a` is null
(`null_conditional_assign.bf`). A bare `.A` resolves against a payload's or a
parameter's enum (`enum_dot_payload_param.bf`). `scope S()` runs `~this()`
(`scope_struct_dtor.bf`), `s.this(…)` constructs in place and `.[3](.(), )`
types each element (`array_dot_init_this_call.bf`). Generic types nested in
a type work (`nested_generic_class.bf`), and so do `(&x).f` and `this in T`
(`addr_member_this_in.bf`).

Since N14: `delete` of a delegate frees the closure env it owns (never a
bound method's object), and a `scope` lambda's env is freed at the end of
its scope; the memory guard names a leaked closure's lambda
(`delegate_delete.bf`). Local functions use the enclosing method's locals
by reference, also when nested or recursive (`local_fn_captures.bf`).
`ref T x = ref arr[0];` (`ref_local.bf`), a delegate type declared in a
generic class (`ClassB<int8>.DelegateB`; `nested_delegate_type.bf`),
`Enum.GetMaxValue<E>()`/`GetMinValue`/`GetCount`, enum case values that
are constant expressions (`-2`, `1 << L.Underlying`; `enum_max_value.bf`),
`e.HasFlag(.B | .C)` and `e.Underlying` (`enum_has_flag.bf`),
`(1..<10).Reversed` (`range_reversed.bf`), `Show(this)` inference and
generic calls in `=> expr` bodies (`infer_from_this.bf`), `const` fields
without `static` (`class_const_field.bf`). `&&` and `||` now short-circuit
(`short_circuit.bf`); before N14 they evaluated both sides.

Since N15: two nested types may share a simple name (`A.ClassC` and
`B.ClassC`, nested enums too); a type name resolves from the current type
outward — its nested types, its bases' non-private ones, the enclosing
type's, then the top level (`type_lookup_scoped.bf`). Dotted type paths
work (`Outer.Inner.Pt p`, `System.String s`; `type_path_qualified.bf`).
`Event<D>` is a local or field type, and `Dispose()` frees the closures it
holds (`event_type_dispose.bf`); a lambda that names a member captures
`this`; `scope => obj.Method` is a method reference. A mixin declared in a
method writes through to the caller local it is given (`local_mixin.bf`).
`typeof(T).Size` (`typeof_size.bf`). A primary constructor
`struct S : this(int a, int b)` declares its fields (`primary_ctor.bf`).

Since N16: a block's local functions are in scope from its start, so one
may call a sibling declared after it, and two may recurse into each other
(`local_fn_forward.bf`). Generic local functions work, with written or
inferred type arguments, and overloads of one name are chosen by arity,
then exact argument types (`local_fn_generic.bf`):

```beef
int FuncT<T>() { return sizeof(T) * 1000 + GetIt() + a; }
if (FuncT<int8>() != 1098) { bad += 1; }
int GetIt(int8 val) { return a + val; }
int GetIt(int16 val) { return b + val; }
```

A local function in a method of a nested type sees its type's fields and
methods (`local_fn_nested_type.bf`); a mixin may declare one
(`mixin_local_fn.bf`). `=> LocalA` / `scope => LocalB` makes a delegate of a
local function (`local_fn_ref.bf`); `dlg.GetHashCode()` is its code address
(`delegate_hash.bf`). `function int(B this, float) m = => GetA;` is an
instance method unbound, `delegate int(float) d = => GetA;` bound to `this`
(`method_ref_unbound.bf`).

Since N17: an enum is stored as its declared underlying type, and a plain
enum as upstream stores it: the smallest of `int8`, `uint8`, `int16`,
`uint16`, `int32`, `uint32`, `int64` that holds every case (`[CRepr]` is
`int32`). Wide values survive casts, `switch`, `HasFlag` and `Underlying`; a
payload enum's tag is an `int8` (`enum_underlying.bf`):

```beef
enum Small { A, B }                       // 1 byte
enum Wide : uint64 { Lo = 1, Hi = 0x1234567800000000 }
enum Flags64 : int64 { None = 0, Low = 1, Bit40 = 1L << 40 }
if ((int64)w != 0x1234567800000000) { bad |= 4; }
```

Local functions may be declared inside lambda bodies, a lambda may be
declared inside a local function and call its frame's local functions
(`local_fn_in_lambda.bf`), and local functions in generic types and generic
methods see the bound type parameters (`local_fn_generic_type.bf`). A local
function may be called before its declaration when its body names no other
local of its block (a block's `const` locals are hoisted). `scope Outer.C()`
and `new Outer.S(3)` name nested types (`new_dotted_type.bf`). `=> M` passed
to a generic method takes the parameter's `function`/`delegate` type
(`method_ref_arg.bf`), and a reference to a virtual method dispatches
(`method_ref_virtual.bf`). A lambda captures the locals named in a `$"…"`
hole and in lambdas nested in its body (`lambda_nested_capture.bf`).

Since N18: `scope => s.M` of a struct method binds a copy of `s` (the
delegate's calls mutate the copy), and `scope => (ref s).M` binds `s`
itself (`method_ref_struct.bf`). `function R(S this, …) f = => S.M` takes
the struct (or a plain enum) by value, also through a member type
`function R Func(S this, …);` (`method_ref_struct_unbound.bf`). `=> M`
passed to a non-generic method is targeted by its parameter
(`method_ref_arg_nongeneric.bf`). `delete mArr` and `~ delete _` of a `T[]`
field free the array (`array_field_delete.bf`). A generic method may return
a concrete tuple type (`generic_tuple_return.bf`).

**Control flow**: `switch` with `case .X(let v) when …`, `if (x case
.Some(let v))`, `foreach` over arrays, ranges, `List` and your own
enumerators, `yield` iterators (`lazy_*`, `yield_*`), local functions. `yield`
is ours, not upstream's: only in a method that returns a `List<T>`, and each
value must be a `T` (N43).

**N25 additions**: pointer arithmetic, `*p`, `p[i]`, `p++`/`--p` step by
elements wherever the pointer comes from: a getter (`list.Ptr + i`), a call
(`h.Get()[4]`), a field (`h.mP += 2`) or a `var` copy
(`ptr_arith_sources.bf`). `{}` takes the next format argument and `$"…"`
formats float and struct holes; `scope $"…"` / `new $"…"` work
(`format_auto_index.bf`). The cascade `x..M()` calls M on x and yields x,
also as `scope String()..Append(s)` (`cascade.bf`). `Span<int32>(arr)`
constructs, as `.(arr)` does (`generic_struct_by_name.bf`); a `List<T>`
converts to `Span<T>`. A value converts to `Result<T>` (`return v;`) and a
`Result<T>` to `T` (`result_implicit.bf`; `Result<T, E>` too since N26). A
`scope` object made in an `if` condition is destroyed when the `if` ends
(`scope_if_lifetime.bf`).

**N26 additions**: `Result<T, E>` converts from and to `T`, and its error
type may be a struct (`result_te_implicit.bf`). A cascade sets fields:
`f..mA = 1`, `f..Bump()..mB = 5`, `scope Foo()..mA = 4`; on a struct
variable it changes the variable, not a copy. `M(.. a, b)` calls M, drops
its result and yields `a`; with several `..` arguments it yields a tuple. A
struct's `ReturnValueDiscarded()` runs when a call's result of that type is
dropped. `var (a, b) = tuple;` binds the elements (`cascade_field_args.bf`).
`out var x` / `out let x` declares `x`, typed by the callee's parameter
(`d.TryGetValue(k, out var v)`), and `var f = ref M(.. var e);` declares
`e`, passes it `out` and makes `f` an alias of it (`out_var_decl.bf`).

**Compile time.** Every compile lowers the whole corlib; before codegen,
NewBF drops each function and global that `main` does not reach (LLVM's
GlobalDCE over internalized symbols), so unused corlib types cost almost
nothing in the object. `NEWBF_TIME=1` prints each phase's time (parse,
lowering per corlib file, LLVM emission, codegen, link);
`NEWBF_NO_DCE=1` keeps every function (to compare, or to inspect an
object). The JIT prunes the same way (N27): `newbf-driver run` and a host
calling `OrcJit::from_ir_entry(&module, &["Program.Main"])` compile only the
entry and what it reaches (hello: 0.12 s to 0.02 s). Since N34 the rest is
not even lowered to LLVM, and the comptime generators and constant folds
compile only what they reach (a comptime program: 0.45 s to 0.05 s); `OrcJit::from_ir` still
compiles everything, for hosts that look up other symbols.

**N27 additions**: `T[N](a, b)` builds a fixed-size array, also as a
parameter's default (`sized_ctor_default.bf`). `System.StringView` (pointer
and length; a String or a string literal converts to it;
`stringview_basic.bf`). `int32.MaxValue` … `double.MinValue`,
`float.PositiveInfinity`/`NegativeInfinity`/`NaN`, `f.IsNaN`, `IsInfinity`,
`IsFinite`, `IsNegative`, `BitConverter.Convert<TFrom, TTo>`
(`prim_max_min.bf`, `float_special_values.bf`). `-0.0f` is negative zero and
`!=` is true for NaN (both were wrong). `=> Math.Pow` picks the overload
the target function type names (`method_ref_overload.bf`). A non-generic
`typealias` works; the corlib has System.Interop's `c_int`, `c_long`, ….
`ref c_int r = ref e.UnderlyingRef` and `e.ToString(str)` (the case name)
on an enum (`enum_crepr_underlying_ref.bf`).

**N28 additions**: payload-enum patterns are read by position: a name
binds, `_` skips, `out a` stores the payload into `a`, `ref a` stores it
only on a match, anything else is a value the field must equal
(`case .B(123):`, a nested `case .One(.Rect(out w, let h)):`), and
`case (.)default:` matches the default value (`enum_payload_patterns.bf`).
`x case .B(out v)` assigns `v` either way (zero on a miss), except as a
whole `if` condition, where it assigns only on a match
(`enum_case_out.bf`). A payload enum is laid out as upstream: the payload,
then the discriminant in its tail padding (`case C(int, int)` makes 17
bytes). A `delegate`/`function` payload is callable once bound
(`enum_delegate_payload.bf`). A declaration as a condition, `if (let v =
maybe)`, `while (let c = cur)`, `if (Node n = e)`, binds the value
(unwrapped) and tests for one (`decl_in_condition.bf`).
`(int64 x, int64? y) = (a, 3);` declares each element, `t case (int64 p,
int64? q)` destructures a tuple (`tuple_typed_decl.bf`,
`tuple_case_pattern.bf`). `offsetof(T, f)` (`offsetof_basic.bf`); `@@y`
names the `y` that a `@y` shadows; `(int32)*p` casts `*p`; `global::A.B`.
Upstream's `[OnCompile(.TypeInit), Comptime]` generator with
`Compiler.EmitTypeBody(typeof(Self), text)` emits into its (non-generic)
type (`oncompile_emit.bf`). `NEWBF_UNDEF_DUMP=1` prints the NewBF IR of a
function the undef lint rejects.

**N29 additions**: generic `typealias`es, also inside generic types
(`ClassA<float>.AliasA1`), including aliases of function and delegate
types (`typealias_generic.bf`). Tuples: a tuple of any values, a tuple
type as a constructor (`(int32 a, float b)(2, 3.0f)`), tuple assignment
`(a, var b) = t;`, `==`/`!=` element by element (`tuple_values.bf`); a
value read through `?.` is a `T?` (`qdot_nullable.bf`). A namespace's
`static { }` block holds globals: its members are found by bare name from
any file, as `Ns.Name` and as `global::Ns.Name`; an `[OnCompile]`
generator there emits into the block (`namespace_globals.bf`). An
attribute implementing `IComptimeTypeApply` runs `ApplyToType` at compile
time on each non-generic type it is on, with `Compiler.EmitTypeBody(type,
text)` and `Compiler.EmitAddInterface(type, typeof(IFace))`
(`comptime_type_apply.bf`). `Compiler.EmitTypeBody` anywhere else (an
`IOnFieldInit` or `IComptimeMethodApply` hook) is an error naming the
hook. `Self.sX`; a `static append` object; corlib's
`ClearAndDeleteItems!`, `DeleteContainerAndItems!` and the other global
container mixins; `String.Set`; `GC.Collect` (does nothing)
(`self_statics_global_mixins.bf`). A generic extension, `extension Box<T>
where T : I { … }`, adds its fields and members to the monomorphs whose
arguments meet its interface bounds (`generic_extensions.bf`).
`System.Collections.List<int>`; `{ ("Abc", 123) }` on a dictionary. A
`String` static initialized from a literal holds it (it was null).

**N30 additions**: named tuple elements: `(int x, int y)` and `(x: 3, y:
4)` keep their names, `t.x` reads and writes the element (`t.0` still
works), and a tuple converts to any tuple of as many elements, named or
not (`tuple_named.bf`). Block expressions: `if ({ var o = scope Object();
n > 9 })`, `int v = { int a = 5; a * 10 }`; the block's `scope` objects
and `defer`s end with it (`block_expr.bf`). `nameof(x)` (the last name of
its argument), two constant strings compare by text, `M(.. scope .())`
constructs the parameter's class, `new Object()` / `scope Object()`
(`nameof_cascade_new.bf`). Anonymous subclasses, `scope Owner() { public
override int Kind() => 2; }` (constructed with no arguments); an `append`
field is an object its owner makes and deletes (`append String mB =
.(1024);`); `append T[n]*` in a constructor is zeroed memory that lives as
long as the object (`anon_subclass_append.bf`). `IComptimeMethodApply`:
`ApplyToMethod` runs at compile time on each non-generic method it is on;
its `MethodInfo` has `ParamCount`, `GetParamName(i)`, `ReturnType` and
prints as `Ns.Type.Name(int a, int b)`, and `Compiler.EmitMethodEntry` /
`EmitMethodExit` add code that runs on entry and on return (the result is
`@return`; the code sees the parameters by value)
(`comptime_method_apply.bf`). `IOnFieldInit`: `OnFieldInit` runs at
compile time on each field it is on; its `FieldInfo` has `Name` and
`DeclaringType` (`comptime_on_field_init.bf`). An `[OnCompile]` generator
and an `IComptimeTypeApply` attribute on a generic type run for each
instance and emit into the generic type; instances that emit different
text are an error (`comptime_generic_owner.bf`). `s.AppendF($"…")` keeps
`{{ }}` escapes. Still missing: per-instance comptime text.

**N31 additions**: `using` fields and properties forward their type's
public members: `cd.mC0 = 123` through `public using ClassC mC;`, methods
(`cd.MethodC0()`), statics through the type (`ClassD.sA0`), chained
(members forwarded into a type forward on), a name-less `public using
Coords;`, and an enum's properties, `Underlying` and `UnderlyingRef`
(`using_field.bf`). The owner's own members win; among `using` members the
first declared wins. An anonymous type in member position (`[Union] struct
{ … } mVals;`, `enum { Left, Right } GetDirection()`, a name-less
`public struct { … };` forwarding its fields) is a nested type
(`anon_member_types.bf`). A plain enum's properties read on its values.
`typeof(T).GetCustomAttribute<A>()` (also `typeof(Self)` and a local
holding a `typeof`) builds the attribute written on `T`, named members
included, as `Result<A>.Ok`, or `.Err`; `HasCustomAttribute<A>()` is a
constant; `if (var a = result)` binds a `Result`'s `Ok` payload; corlib
types report `System.`/`System.Collections.` in `GetFullName`; a `Type`
formats as its whole name (N44; `reflect_attr_fold.bf`). `a..<b` and `a...b` outside
a `for` are corlib `Range`/`ClosedRange` values with `Contains`, `Length`,
`Start`, `End`, `Reversed` and `ToString` (`range_values.bf`; a program's
own `Range` type shadows corlib's). `s == .(1, 2)` builds the struct as
the other side's type. `f.Invoke(args)` on a function local, `&list[i]`,
`for (x in sizedArray.GetEnumerator())` (`misc_n31.bf`).
`int64.Parse(sv, .HexNumber)` / `uint64.Parse` with `NumberStyles`,
`Int`/`UInt` limits, `T.MinValue` for a type parameter bound to a
primitive, and `decltype(e) x` locals (`int_parse_styles.bf`).

N32: `^n` is an `Index` from the end; a range with an `^n` operand or an
open end (`1...`, `...^2`, `..<^2`, `...`) is an `IndexRange`; a List, an
array or a Span indexed by one (or by `a..<b`) gives a `Span<T>`, with
`Reversed` (`index_slices.bf`; a program's own `Index`/`IndexRange`
shadows corlib's and takes those indexers away). A `for` over an
enumerator object calls its `Dispose()` on every exit, and `for (int i <
n)` reads `n` before each pass (`loop_dispose_count.bf`). In an
`ApplyToType`, `type.GetFields()` lists the type's declared fields with
`Name`, `FieldType`, `MemberOffset`, `IsInstanceField` and
`DeclaringType` (folded at compile time from the declaration), and
`type.IsUnion` reads the type (`comptime_get_fields.bf`); `Runtime.Assert`
and `Runtime.FatalError` exist. `[IgnoreErrors(true)] { …; v }` is
`false` when its block does not compile and `v` otherwise
(`ignore_errors_block.bf`). Still missing: run-time attribute data for
value types, `Type.GetMethods`/`Invoke` at run time, `GetGenericArgType`.

N33: in a `[Comptime]` method, `typeof(T).GetMethod(i)` (also through
`(TypeInstance)` and a local holding the `typeof`) gives
`.Ok(method)` or `.Err(.NoResults)`, `GetMethod("Name")` finds one and
`GetMethods()` lists them, with `Name`, `ParamCount` and `IsStatic`,
folded from T's declaration; a `[Reflect]` type keeps the run-time table
(`comptime_get_methods.bf`). `EmitTypeBody` into a plain enum works, from
a generator in the enum or an `IComptimeTypeApply` on it
(`comptime_emit_enum.bf`). A generic method with `where C : const int`
takes `C` from an explicit argument (`M<3>`, `M<const -2>`) or from the
number of `params float[C]` arguments, and `C` is a value and an array
length in its body; `params T[N]` packs into a fixed-size array; a
fixed-size array passes as an `IEnumerable<T>` and to `List.AddRange`
(`const_generic_method.bf`). `[k] = v` entries in an initializer call
the indexer setter (`init_index_entries.bf`), and a compound entry
(`mB += 10`) combines with the field (`init_compound_entry.bf`; before
N33 it stored the right-hand side alone). A fixed-size array
converts to a `Span<T>` over its own storage, `int[?](a, b)` builds one,
`sizeof(decltype(e))` works, `==` on arrays of a class uses its `<=>`, and
a generic call in a member mixin is inferred (`sized_array_n33.bf`).

N34: an initializer may start with member declarations; they make an
anonymous subtype of the base, a class or a struct, whose constructor takes
the base's arguments: `var sc = StructC(456) { public int mB = 567; {
_.mB += 1000; }, mB += 10000 };` (`sc.mB` is readable through the `var`).
A block entry `{ … }` runs in order with `_` the new object, with or without
member declarations; a single-argument `Add` gives a `.(…)` or `(.)x` entry
its type (`init_members_anon.bf`). Not in a generic type, nor with
constructor arguments to a generic base. `new C()` runs a constructor whose
parameters all have defaults (`this(int a = 3)`; it used to run none), and
constructor arguments that fit no constructor are an error. `Compiler.Mixin("text")` with constant text puts its statements where the
call is, and `Compiler.MixinRoot("text")` in a `[Comptime]` method puts them
before the statement that calls the method (`comptime_mixin_text.bf`). A `"""` literal loses the
indentation of its closing line, and `\x41`, `\u{e9}`, `\a`, `\b`, `\f`,
`\v` work (`string_multiline.bf`).
Const generic types (`class A<T, C> where C : const int`, also an enum, bool
or `const String`) are copies per value: `A<int, 3>`, `A<T, const C + 100>`,
`A<const Mode.A>`, `A<"text">`. `comptype(F(…))` works when `F` only
returns one `typeof(X)`. `T[3]` works in a generic type
(`const_generic_type.bf`). A `var` or `let` field takes the type of its `new`
or literal; any other initializer is an error that asks for the type
(`var_field.bf`). `{x:X4}`, `{x,-8:F2}` in an interpolated string are
formatted (they used to lose the format); `ToString(s, "R", null)` is the
shortest round-trip text of a float (`interp_format.bf`). `Parse` takes a
`StringView`, which has `Substring`, `IndexOf`, `Trim`, `Split` and friends,
all without copying (`string_view_parts.bf`). A delegate can be called from
another lambda that captures it, from a tuple (`pair.1()`), a field of a
type parameter, an `out` parameter or a method's result held by `let`; a bare
lambda argument (no `scope`) assigns the caller's own locals
(`delegate_capture_call.bf`). A call of a generic
method may leave out parameters with defaults (`generic_default_args.bf`).
A comptime
generator that uses a member another generator emits waits for the round
that has it.

N35: a delegate type is a type argument with its signature: `List<Action> l;
l.Add(scope () => …); l[0]()`, `for (let f in l) f();`, `d["k"](3)` of a
`Dictionary<String, Func<int, int>>`, `new Action[n]` (`delegate_type_args.bf`);
also kept in a generic struct's `T` (`generic_delegate_holder.bf`). Static
`Event<…>`, `event` and delegate fields work, and `.Empty` for an `EventArgs`
parameter (`static_events.bf`). `=> obj` of an object with an `Invoke`, and
`=> ev` of an event, are delegates (`arrow_objects.bf`). `params xs` passes an
array, a span or a list as the whole `params Span<T>` argument, also through a
delegate type with a `params Span<T>` tail (`params_forward.bf`); `AppendF(fmt, params objects)` of a
`Span<Object>` that is not empty stops the program with an error. Generic
methods may differ only in their number of arguments (`generic_by_arity.bf`). A
static property is read and assigned by its bare name inside its type
(`static_property_bare.bf`). A `function R(C this, …)` value takes `=> C.M`
(that class's own method), `=> obj.M` (the override `obj` has), `=> obj.M<T>`,
`=> T.M`, and by assignment as well as in a declaration; `this` may be a class
derived from the method's, and with `(.)=> C.M` or `(function …)=> C.M` a base
of it. `mut S this` passes the struct's address. A method or function value
whose parameters do not fit is an error (`fn_this_refs.bf`). A call may name
its arguments, `F(b: 2, a: 1)`, `.(y: 4, x: 3)`, `new C(b: 2, a: 1)`; they are
evaluated as written and parameters with defaults may be left out anywhere
(`named_args.bf`; not for a generic method). `System.Numerics` has `float4`,
`int32_4` and `bool4` as plain structs, read only by a program that names one
(`numerics_vectors.bf`). `===` never calls `operator==`. An `in` parameter and
a large struct are passed by value: upstream passes the caller's own storage,
which shows only when a program writes through its address (the one test of
MethodCalls.bf that fails).
`Compiler.Mixin(F<T>(expr))` computes its text at compile time, per instance
of a generic method, where `expr` may be a `C expr` parameter with `where C :
const String` given a literal (`comptime_mixin_computed.bf`). The text cannot
depend on the method's locals; in a generic method it cannot hold a lambda or
name a generic type that nothing else uses. A const generic value may be a
range (`A<int, -3...3>`, `2...`) or the name of a constant of any type in an
enclosing type (`A<const cPair>`); `value as T?` and `value is T` of a struct
or float value are decided by its type (`const_generic_values.bf`).
`Console.WriteLine` takes a `float` and a `double`.
A `T[?]` takes its length from text too (`char8[?] a = "Abcd"`, a const
`String`, `"Test".ToConstNativeW()`; `sized_array_text.bf`). A property or
method that returns `ref T` names a place: it can be assigned, compound
assigned, passed by `ref` and, when it is an `Event`, subscribed to
(`ref_returns.bf`). The corlib has `RefCounted` and `RefCounted<T>`, read
only when a source names them (`ref_counted.bf`); with them came `operator->`
(`x->M()` goes to what the operator returns), conversions between two classes
by an `operator implicit`, `new T(a, b)` in generic code, `Self` in a generic
type, and `where` clauses on a generic type's methods: one whose clause the
type argument does not meet is not there. `Bin<Thing>.Make(3, 4)` and
`Bin<Thing> b = .Make(3, 4)` infer a static generic method's type arguments
(`generic_static_infer.bf`). A character literal above `0xFF` is a `char16`,
above `0xFFFF` a `char32`.
Operators (`operator_resolution.bf`): the overloads of both operands' types
are weighed together; `[Commutable]` ones also with the operands swapped; a
comparison with no operator of its own is the negation of its opposite;
`ref` operands are passed where they are; `&+`, `&-` and `&*` take their own
operator first; `operator+<T2>` is generic; `++`/`--` and `v op= w` use
`operator++` and `operator op=` (a static `operator op` comes first). A
conversion takes the nearest number type, and an `explicit` one counts only
in a cast. `const String` sums (`cA + "b"`) are constants.
Numbers (`numeric_types_n35.bf`): `var x = a + 2` has the type of `a` when
the literal fits it (an 8-bit `a` gives `int`); a signed and an unsigned type
of which neither holds the other meet in `int`; a `Result` of a number takes
part in arithmetic and compares with `.Err(.Overflow)`; every integer type
has `Parse(text, NumberStyles)`, and `'` separates digits.

**Comptime and reflection**: `[Comptime]` evaluation, `EmitTypeBody`
generators, `typeof`, field and method reflection (`comptime_*`,
`reflect_*`).

**Run-time reflection** (N38, `reflect_invoke.bf`): `type.GetFields()`,
`GetField("mA")`, `GetMethods()`, `GetMethod("Run")`, `BaseType`,
`GetGenericArg(i)`; `field.GetValue(obj)`, `GetValue(obj, out val)`,
`SetValue(obj, val)`; `method.Invoke(obj, args…)`, which gives a
`Result<Variant, MethodInfo.CallError>`. A program that calls one of these gets
the tables of the types it names in a `typeof` or marks `[Reflect]`, and of no
others. An argument must be of its parameter's type; for a `ref` give a box,
whose value changes. A method that takes or gives a pointer, an array, a
delegate or an interface cannot be called this way (`.Err(.NotCallable)`).
Since N43 (`n43_member_flags.bf`, `n42_reflected_names.bf`) the lists are
upstream's: a type's own members first (fields as written, static ones among
them; methods by name), then those of its bases, the overridden ones too;
`GetFields(flags)` and `GetMethods(flags)` take `BindingFlags`, `IsPublic` and
`DeclaringType` are there, and constructors are not listed. `type.CreateObject()`,
`Variant.GetBoxed()` and `type.GetFullName(s)` work.

Types by number (N46, `n46_types_by_number.bf`): `type.UnderlyingType` of an enum,
a pointer or an array of a fixed size, null of others; `type.TypeId`,
`Type.TypeIdEnd` and `Type.[Friend]GetType(id)`, which is null for a number that
is no type's of the program (the numbers have a gap: those of classes come first,
the others from 0x40000000); `type.TypeCode`, `type.FieldCount`,
`method.GetParamName(i)`, and `method.GetParamCustomAttribute<A>(i)`
(`n46_param_attributes.bf`). `type.IsBoxed` is always false, as the type of a box
is here that of what it holds.

`Compiler.IsComptime` is true in what runs at compile time. `Compiler.Assert(cond,
"text")` is an error where `cond` is plainly false; where only the run can tell,
it stops the program.

**Files** (`file_io_temp.bf`): `File.ReadAllText`/`WriteAllText`/`Exists`/
`Delete`, `Directory.*`, `StreamReader`, `StreamWriter`, and `Path.GetTempPath`.
These calls return upstream's results (N43): `Result<void, FileError>` for those
that give nothing, and an error is `.FileOpenError(.NotFound)` or the like.
`Delete` of a file that is not there is no error. `File.Move`, `Copy`,
`GetLastWriteTime`, `StreamWriter.Flush` and `AutoFlush` are there.

**Streams in memory, and lengths of time** (N41, `record_stream.bf`):
`MemoryStream`, `FixedMemoryStream` and upstream's `Stream` (`Read<T>()`,
`Write(v)`, `Peek<T>()`, `WriteStrSized32`, `Align`, `CopyTo`, `Position`,
`Length`), of which a program may derive its own: `TryRead` and `TryWrite` give
a `Result<int>`. A `FileStream` has its `Length` and `Position` (N42), writes at
once (it has no buffer), and `Open(path)` opens for reading alone where the file
may not be written. `TimeSpan` is upstream's, but as text it has the invariant
form alone (`1.02:03:04.0050000`).

**Streams that wrap others, and hashes** (N46; `n46_streams.bf`,
`n46_hashes.bf`): `NullStream`, `Substream`, `DynMemStream` and
`BufferedStream`. `System.Security.Cryptography` has `MD5` and `SHA256`, of a
span at once (`MD5.Hash(span)`) or of pieces (`Update`, `Finish`), whose results
print as hex, can be parsed and compared; `HashEncode` writes them shorter.

**More collections** (N46; `n46_linked_list.bf`): `LinkedList<T>` with its
nodes, `BinaryHeap<T>`, and `Comparison<T>`.

**Other programs** (N46, `n46_processes.bf`): `System.Diagnostics` has
`SpawnedProcess` and `Process`, started with a `ProcessStartInfo` (file,
arguments, folder, environment, and which of its three streams to take):

```beef
ProcessStartInfo info = scope .();
info.SetFileName("/bin/cat");
info.UseShellExecute = false;
info.RedirectStandardInput = true;
info.RedirectStandardOutput = true;
SpawnedProcess p = scope .();
if (p.Start(info) case .Ok) { … p.WaitFor(); int code = p.ExitCode; }
```

A program that is not there is an `.Err` of `Start` (upstream's, on a Mac and
on Linux, starts and ends with 255). One that a signal ended has 128 and the
signal's number. Not there: the list of what runs, its names and windows.

**Sockets** (N46, `n46_sockets.bf`): `System.Net.Socket` for TCP: `Init`,
`Listen(port)`, `AcceptFrom`, `Connect(address, port)`, `Recv`, `Send`,
`Blocking`, `Close`; `LocalPort` is ours, for `Listen(0)`. Not there: UDP,
`Select`, `Poll`, options of a socket, the questions to a name server.

**Cultures** (N46, `n46_culture.bf`): `CultureInfo` is there so that
`x.ToString(s, "X4", CultureInfo.InvariantCulture)` compiles. There is the one
culture.

**The date, the environment, questions to lists** (N42; `n42_month_calendar.bf`,
`n42_stock_list.bf`, `n42_ini_settings.bf`): `DateTime` is upstream's, with
`ToString("yyyy-MM-dd")` and `$"{d:HH:mm}"`, in the one culture there is
(English, US), without eras. `Environment` has the variables, the command line
(what `Main(String[] args)` was given), `Exit`, `TickCount` and the names of the
system. `using System.Linq;` brings upstream's `Linq`: `Where`, `Select`, `Sum`,
`Max`, `ToList` and the others, all of which take what a `for` can go through.

## Rules that N41 made as strict as upstream's

- **A character and a number give a character** (`'a' + 1` is a `char8`), so
  `int n = c + 1` and `sum + s[i]` need a cast: `(int)c`, `s[i] - '0'` (two
  characters give a number, and can be neither added nor multiplied). `IndexOf`, `Count` and `Length` are `int`: an
  `int32` takes one with a cast.
- **A type out of sight is refused**: one in a namespace needs the `using` or
  the full name. (The corlib's own are found without.)
- **A result of `Result` that is an error and that nobody looks at stops the
  program**; `.IgnoreError()` says that it is meant. So does `.Value` of an
  empty `T?`, and a cast of one to `T`.
- **Division of whole numbers by 0** is an error for a constant, stops the
  program where the checks are on, and is the processor's answer (0 on Arm)
  where they are off.
- **At compile time** a fault of the program (an index out of range, a
  `FatalError`, a null) is an error of the call that started it.
- **An extension's method replaces its type's** of the same parameters, for the
  type's own code as well; `base.M()` in it calls the one replaced. One that
  would replace a method of the corlib is refused, and so are two extensions
  that replace one method.
- **Of generic methods that differ in `where`**, the narrower clause that is met
  wins, and a type's own method wins over an extension method of `this T`.

`a?[i]` and `a?.b[i]` are null when `a` is (`null_index.bf`). `(c ? "" : view)`
and `a ?? new .(3)` take the type of the other side (`joined_types.bf`).
`s.Trim('-')` takes off a character.

## Rules that N42 made upstream's

- **Fields** lie in upstream's order: the largest alignment first, the rest as
  written, unless the type is `[Ordered]`, `[CRepr]`, `[Union]` or packed. So
  `sizeof` and `InstanceSize` are upstream's. Since N43 the room at the end
  of a base is used again, as there. `typeof(C).Size` of a class is that of a reference, 8.
- **A hidden member** (`new int M()`, `public new int mX`) is another one. Generic
  code and an interface reach the one their constraint or interface names. Two
  fields of one name in one type are refused.
- **A name in a pattern is compared**: `case .Some(k)` asks whether it is `k`;
  `case .Some(let k)` names it. `case when n > 3:` stands alone or among others
  (`case 1, when n > 3:`) and does not count where all cases must be there.
- **Names declared in a condition**: those of an `if` before the first `&&` or
  `||` stay after it, as in `if (!(Find() case .Ok(let x))) return;`. All others
  are for the statement alone. One named like another hides it and leaves it as
  it was.
- **Overloads**: a lambda goes to the one it compiles as; a text is a `String`,
  else a `StringView`, else a `char8*`, and never an object of another class; of
  generic methods the closest wins (`F<T>(T[])` before `F<T>(T)`, and by their
  `where`). `this` of a struct is the struct. Where nothing decides, it is an
  error.
- **Mixins**: what one makes by `scope` or defers goes at its end; `scope:mixin`,
  `defer:mixin` wait for the caller's block, `scope:LABEL` for the label's. Of
  several with one name the fitting one is taken, and its `where` must hold. One
  that ends in `ref a` is `a` itself. A mixin within itself is refused.
- **An unbraced `if` or loop** is a block: what is made by `scope` in it is gone
  after it (a warning says so, as upstream's does).
- **Count of elements**: `int[3](1, 2)` and `int[2](1, 2, 3)` are refused, unless
  `int[3](1, )` says that the rest are 0. `new T[n]*(a, b)` has room for `n`. With the checks on, more elements than a run-time `n` has room for stop the program.
- **A method that is named and not called** is refused, with a hint.
- **The destructor of a delegate** (`new () => A() ~ B()`) runs when it is deleted.
- **Warnings** go to the error output and stop nothing: a local named like
  another, and the two on unbraced blocks.
- **`typeof`** is there for pointers, arrays, tuples and function types as well
  (`IsPointer`, `IsArray`, `IsTuple`…); `typeof(T) == typeof(X)` in a condition
  of generic code decides which arm is compiled at all.
- **Attributes at run time**: `GetCustomAttribute<A>()` and
  `HasCustomAttribute<A>()` on a type, and on a field or method that reflection
  gave (`n42_csv_objects.bf`).
- **Ranges and `^n`** are values: `let r = 1...^2; list[r]`.
- **Const parameters** are inferred from types (`Plus(Grid<T, W> other)`,
  `n42_matrix_shapes.bf`), and `Grid<int, 2>` is another type than `Grid<int, 3>`.
- **A type nested in a generic one** has its own statics for each instance.
- **`default(int)` for an `int?`** is 0, not null.
- **`static` methods with a body in an interface** are each implementing type's
  own; `Self` and the interface's other statics in it are that type's.

## Rules that N43 made upstream's

- **Counts**: `int[4] b = .(1, 2, 3)` is refused; `.(1, 2, )` says that the rest
  are 0.
- **Declared twice**: types, methods with the same parameters, fields,
  properties and cases. So are types that contain themselves, and generic types
  that need ever larger ones.
- **A struct's constructor** gives every field a value that has none of its own.
- **`T?` of a class** is refused: a class may be null as it is.
- **Order**: in `a[i()] += f()` and in an indexer's arguments the target comes
  first, then the value (`n43_order.bf`).
- **`mut`**: a method that is not `mut` calls none that is, and reads no `get mut`.
  Of `get` and `get mut`, or a method in both forms, the `mut` one is taken where
  the target may change. A property whose `set` is not `mut` can be set on a
  struct that is returned by value (`handles[i].X = 3`,
  `n43_set_elsewhere.bf`); one with `set mut` not, nor on a `let`.
- **A statement does something**: `x == 1;`, `a + b;` and `x;` are refused, and
  `(void)x;` says that it is meant. A `const` local has a value.
- **Delegates** fit when their parameters do; `=> M` finds the overload and the
  type arguments (`n43_named_methods.bf`).
- **`is`** of a value asks for its type at compile time: `5 is int` is true.
- **An object is shown by its own class**: `Console.Write(a)`, `$"{a}"` and
  `a.ToString(s)` ask the `ToString` of what `a` refers to, also where the
  variable is of a base class or an interface, and give its class's name where
  there is none (`n43_object_text.bf`).
- **Patterns**: a name that two patterns of one `case` bind is refused (each has
  its own there, and only the last one's is seen). `var ref x` is the place in the
  enum. A `case` of booleans or texts does not count where all cases must be
  there.
- **Destructors of fields** (`int mA ~ Done(_);`) are checked as methods are
  (`n43_field_ends.bf`).
- **Enums**: operators, conversions, static members and interfaces of an enum
  that is a number are its own. **Operators of a `T?`** are those of `T`, and null
  where a side is (`n43_lifted.bf`; unary ones and `++` are refused, as there).
- **A `String`** is made of nothing, a number (the room), a text, a view, a
  `Span<char8>`, a `char8*`, parts of these, or several texts
  (`scope String("a", "b")`); of anything else it is refused. A constructor that a
  program adds to a class of the corlib needs no `: this()`.
- **An extension of a type with constants** (`extension Ring<T, N>` of
  `class Ring<T, N> where N : const int`) is part of every one of its copies; a
  method of a `static { }` block may be given as a delegate; `GetType()`,
  `ToString(s)` and `GetHashCode()` need no `this.` (`n43_more_forms.bf`).
- **Interfaces by an extension** (`n43_ext_ifaces.bf`): `extension Shelf<T> :
  IFirst<T> { … }` of a generic class, struct or `List` is heard (the call went
  to no method). A `Box<float>` is no `ITake<int>`, and is refused as one.
  `T.Parse(s)` works where `T : IParseable<T>`, also for the numbers; and
  `ICollection<T>`, `HashCode.Mix`, `ConsoleColor` are there.
- **Through an interface** (`n43_iface_args.bf`): `panel.Put(default)`,
  `view.Area(.(3, 4))`; and a property the interface gives a body to, read of a
  `T : ISized`. `scope Outer.Pod<int>()`, a generic type inside another type,
  is made and read.
- **A dot before a name** (`n43_dots.bf`): `.Big` and `.Round(2)`, a static
  property and method of the type wanted, work for an enum too; `case A(int a),
  B, C(int c);` declares three cases; `if (Pair() case (1, let z))` gives `z` its
  own type (it was read as a pointer).
- **Characters** (`n43_wide_chars.bf`): `'é'` is a `char16` and `'😀'` a
  `char32`, as there, and print as themselves (they printed as numbers);
  `StartsWith`, `EndsWith`, `Insert` and the padding of a `String` take them.
- **Dictionaries and sets keep their order** (`n43_map_order.bf`): the entries
  come in the order they were added, and one added after a `Remove` takes its
  place, as there (they came in the order of their hashes).
- **`x.GetType()`** (`n43_type_of_value.bf`) of a struct, a number, a tuple, an
  array or a generic's `T` is its declared type (a struct's was rubbish); a
  tuple in an `Object` is shown as `(int a, float b)`.
- **Lengths by a call** (`n43_const_calls.bf`): `int[Pow(2, 3)]` and a constant
  that a call gives, where the static method is the program's and uses whole
  numbers, `bool`, `if`, loops and calls alone. Another is refused (it was a
  pointer).
- **A type's own conversions** (`n43_conversions.bf`): `(int)obj` through the
  class's `explicit operator int` (it was the object's address), to a struct
  and to another class; `implicit operator bool` in `if`, `while`, `!`, `?:`,
  `&&`. Named arguments beside a `params`; `.Err` as one part of `?:`.
- **In the library** (`n43_library.bf`): `Version`, `BitConverter`,
  `String.Escape`/`Unescape`, `HashSet.RemoveWhere`, `TryAdd`, `GetAndRemove`,
  `Queue.Front`/`Back`, `Dictionary.TryGetRef`, and all of `NumberStyles`.
- **Boxes**: a struct or a number given as an interface or an `Object` is boxed
  for the method at hand. A method that returns such a box is refused, as there
  (`IEnumerator<int> Each() => mList.GetEnumerator();`: write `new box`, and the
  caller deletes it); one that puts it in a field, or a loop that adds it to a
  list, gets a warning.
- **`nameof(x)`** wants something that is there.
- **Characters** take no part in `*`, `/`, `%`, `<<`, nor floats in `&`, `|`, `^`.
- **Names**: a type that two `using`s name is ambiguous; `Ns.Type` works from any
  namespace that holds `Ns`. The program's own `class Pool` or `struct Span` is
  checked as its other types are.
- **Numbers as text** (`n43_formats.bf`): `{:+0.0;-0.0;zero}`, `{:0.#%}`,
  `{:0.00E+00}`, `{:G3}`, `{:C}`, and texts in quotes.
- **`IHashable`** may be the type of a variable, and an enum or a struct with
  `GetHashCode` is a key.
- **`SplitList<T>`** (`n43_split_list.bf`) keeps each field of `T` in a column of
  its own: `l[i].mX`, `l.Data.mX` (a `Span`), `l[i].Value` and `for (var e in l)`.
  Its parts are called `SplitListEntry<T>` and so on here, which `SplitList<T>.Entry`
  names too.
- Habits of other languages (`throw`, `try`, `foreach`, `goto`, `lock`, `{1, 2}`,
  `int a[3]`, `object`) are answered with the Beef form.

## Rules that N45 made upstream's

- **Which overload** (`n45_overload_values.bf`, `n45_closer.bf`). An argument by
  name, `(.)x`, `new .(…)`, a tuple, a lambda and `=> M` go to the overload they
  fit; where more than one is as good it is an error. In a generic method
  `F(v)` of a `T v` is the `F(int)` in the instance where `T` is `int`, and the
  `F<T>(T)` in the others.
- **A constant as a type argument**: `F<N>(N n) where N : const int` is called
  as `F(100)` or with a `const`, and goes before an `F(int)`;
  `F<T, N>(T[N] a)` takes both from an `int[3]` (`n45_where_methods.bf`).
- **A method's own `where`**: `void Close(T x) where T : IDisposable` in a
  generic type is there for the types that have the interface.
- **Values that fit** (`n45_choices.bf`, the refused ones in
  `refuse-corpus/n45_values.bf`). The sides of `?:` and `??`, an index, an
  operand, a case and what a lambda gives are converted as any other value is,
  or refused at their line. A number returned as an `Object` is refused, as its
  box is gone when the method ends; one kept in a field is a warning, as there.
  `new box n` is right for both.
- **An enum** may have constructors (`Shape(3)`, `Shape s = .(3)`; `this` is
  assigned in them) and stored static properties (`n45_forms.bf`).
- **`Compiler.Mixin`** (`n45_mixin_text.bf`) also works in a lambda, and with a
  constant of the method in its text: `Compiler.Mixin(scope $"b += {c};")`.
- **`(1, 2, )`** as an array leaves the rest zero; `(1, 2)` for an `int[3]` is an
  error.
- **Tuples**: `let (a, (b, c)) = t`, `(a, (b, _)) = t`, `(1, "ab").1.Length`.
- **Objects made in place** (`n45_append_objects.bf`): `append T(args)` in a
  constructor with `[AllowAppend]`, `delete:append`, `type.CreateObject(alloc)`,
  allocators that are structs, and `[Align(n)]` on a field (`n45_structs.bf`).
- **Interfaces** (`n45_interfaces.bf`): static methods, called by the
  interface's name or that of a `T`, and generic methods, which each class
  answers with its own. A generic method cannot be `virtual`, `abstract` or
  `override` (an error).
- **A pointer in an `Object`** (`n45_pointer_objects.bf`): `Object o = p` keeps
  the pointer and its type; `(int*)o` gives it back and stops the program where
  the object holds none. As an interface of the struct it points to, calls go
  to that struct. Its hash is the address.
- **Reflection** (`n45_reflect_places.bf`): `Variant.CreateReference`,
  `CreateOwned`, `FieldInfo.GetValueReference`; a field or a method takes its
  object, and each argument, as an object, a pointer or a `Variant`.

## Rules that N44 made upstream's

- **No value yet**: a local function, a lambda and a local mixin are read where
  they are first called: what they read must have its value by then. What a
  lambda with `[&]` or a local mixin sets is set from there on; what only a local
  function sets is not, as there: give it a value where it is declared, or use
  `out`. A struct has its value once each of its fields
  has (`n44_unset_filled.bf`).
- **Constants** that have no room in their type (`cU16 + 1`,
  `int32.MaxValue + 1L`) are refused; `&+` goes round. So is arithmetic between a
  number with a sign and one without, where neither holds the other
  (`uint64 + int`): write a cast.
- **`int32` worked out for a `double`** is worked out in its own type, and for an
  `int` as an `int` (`n44_numbers.bf`).
- **The last `;` of a block** is needed too.
- **What only an interface has a body for** is asked of the interface, not of the
  class: `((IShape)c).F()`, or behind a constraint. An interface has no fields
  and no constructors. In an interface's own static bodies a bare `Get(n)` or
  `Step` is each type's own, also one written `IFace.Get` (`n44_face_statics.bf`).
- **Enums without values** go wherever an interface that they list is wanted,
  boxed and in generic code (`n44_enum_faces.bf`). Their methods may be overloaded,
  take lambdas and arguments by name (`n44_owners.bf`: each call went to the first
  of them), and their properties may be set (`n44_enum_property.bf`). An enum's own
  conversion to a class or a struct is heard.
- **Numbers as interfaces**: `IFormattable f = 5`, `IEquatable<int>` behind a
  constraint, and what an `extension int : IMine` adds (`n44_number_faces.bf`).
- **Types nested in generic ones**: `Outer<int>.Inner<float>`, and `Inner<float>`
  from within (`n44_nested_generic.bf`). `T()` in generic code makes a value.
- **A type is shown by its whole name**: `Console.Write(typeof(T))`, and an object
  without a `ToString`, give `System.Collections.List<int>`; `GetName` gives
  `List`.
- **Which overload**: by what an array or a pointer is of, by `Span` beside an
  interface, by `where` (`n44_overloads.bf`). `D(4)` where the constructors take
  a `uint8` and a `double` takes the `uint8` one. An indexer or an operator that
  differs from another only by what its array or pointer is of is refused.
- **Once**: what stands before a `.` is evaluated once (`n44_once.bf`: `F().Abs`
  of a number ran `F` three times).
- **`c ? a : b`**, with nothing wanted, is of the first one's type if the second
  converts to it, else of the second's; `null` of a `T?` stays null in
  `c ? n : 5` (it was 0; `n44_types_met.bf`).
- **A lambda** is no number, enum or array, and no delegate with another number of
  parameters (it gave its address). `Lazy<T>(.None, dlg)` takes the delegate that
  makes the value second, after the mode, as there.
- **`(int?)obj`** is null, or the value in the box (`n44_unbox_nullable.bf`).
- **C functions that end in `...`** can be called: a small number goes as an
  `int32`, a `float` as a `double`, a `String` as its text. **A `String` where a
  `char8*` is wanted** is its text with a 0 behind it, and no longer the address
  of the object (`n44_c_rest.bf`, `n44_text_pointer.bf`).
- **Forms** (`n44_forms.bf`): `uint8 c = .Parse("7")`, a local function that is
  one of several as a value, a mixin's arguments by name (evaluated in the order
  of its parameters).
- **In the library** (`n44_library.bf`): `Guid`, `Lazy<T>`, `StringStream`,
  `Console.In`, `Environment.OSVersion`, `String.Join` of a `Split`,
  `String.Concat`, `Runtime.NotImplemented`. `Lazy` calls the delegate it is
  given to make its value (upstream's makes a `T` of its own). `OSVersion` says 5.0
  off Windows, as there.

## Rules that N47 made upstream's

They are what upstream's own libraries and Beefy2D use; each name is of a corpus
program.

- **Which overload**: a class's own method that takes the arguments goes before a
  base's, though that one fits better (an `override` counts as its base's;
  `n47_own_before_bases.bf`); `base.M(x)` finds the nearest base that has an `M`
  for `x` (`n47_base_overloads.bf`). Local functions may be overloaded and call
  each other (`n47_nearest_overloads.bf`).
- **`(.)x`** knows its type as an index, a `case`, in a comparison and in an
  overloaded call (`n47_casts_told.bf`). `x < default` is the `default` of `x`.
- **Casts**: a pointer is cast to no object or array (an error; it gave a broken
  object). A `function` may be compared with 0 (`n47_function_is_number.bf`).
- **`Nullable<T>`** and `T?` are one type.
- **Conversions**: `static Rect<T> operator implicit<T2>(Rect<T2> r)` is used
  (`n47_generic_conversion.bf`). `base.ToString(s)` in an enum's own `ToString`
  is the name of the case.
- **`struct K : uint64`**: a cast to the number it is made of, or back, calls no
  operator of its own; without a cast its `operator implicit` is called
  (`n47_number_underneath.bf`).
- **Events**: `a?.mEvent.Add(…)`, and `for (let d in mEvent)`
  (`n47_of_events.bf`). `d.GetFuncPtr()` and `d.GetTarget()` of a delegate.
- **Names**: `@x` is the `x` that an inner `var x;` hides; an alias may have the
  name of the generic type that it stands for; a type declared in an `extension`
  is the extended type's (`n47_enum_of_extension.bf`); a bare name is sought in
  the types around.
- **`fallthrough`** at the end of a `case`, and `Compiler.CallerLineNum` and the
  like in a mixin (`n47_called_where.bf`).
- **Names** may have the letters of any language: `größe`, `Δ`
  (`n47_names_of_letters.bf`). An accent that is a character of its own after its
  letter, and the signs that upstream takes too (emoji), are refused.
- **`"\xFF"`** is that byte. (Above 0x7F it was refused.)
- **`[StaticHook]`** (`n47_static_hook.bf`): `[StaticHook(typeof(S))] struct Hook {}`
  has, for each static method of `S` with the attribute, a field `sName` and a
  `Name` that calls it where it is set.
- **`TypeInstance`**: `t as TypeInstance`, its fields, `FieldInfo.MemberOffset`.
- **Encodings** (`n47_encodings.bf`): `System.Text.Encoding` with `ASCII`, `UTF8`,
  `UTF16` and those with a mark; a `StreamReader`, a `StreamWriter` and
  `File.WriteAllText` use the one they are given. UTF-8's mark at the start of a
  file is passed over. A UTF-16 file read without naming its encoding is bytes.
- **A case that two enums have** (`.A | .B`, `b ? .A : .B`) is of the enum that
  the overload, or another argument of the same `T`, says (`n47_cases_told.bf`).
- **`new:alloc T()`** of a static allocator, in a local function and in a lambda.
- **`@x.Remove()`** in a loop over a dictionary's `Keys` and `Values`, and
  `@x.Remove()`, `@x.RemoveFast()` in `for (var x in ref list)`
  (`n47_taken_out.bf`).
- **Paths, folders, texts** (`n47_of_the_ide.bf`): `Path.Equals`,
  `Path.WildcareCompare`, `Directory.Enumerate` with a pattern, `LastIndexOf` with
  a start, the longer `String.Compare`, `String.StackSplit!`,
  `Dictionary.TryAdd(key)`. `AppendF` and `Console.Error.WriteLine` answer with a
  `Result`.
- **Patterns**: `case let .A(x, y)` declares each name (`n47_let_before_case.bf`);
  `case .Ok(int len)` (`n47_case_with_a_type.bf`); `p case .A(let x)` where `p`
  points to the enum (`n47_case_through_pointer.bf`). A case that has the name of
  a generic method is the case (`n47_case_named_like_method.bf`).
- **Bodies and parameters**: `set => Mixin!(…)` (`n47_setter_is_a_mixin.bf`);
  an `out T[] m` is an array in the body (`n47_out_array.bf`); `Swap!(a.P, b.P)`
  of properties that give a place (`n47_swap_places.bf`); a generic local function
  beside one that is not (`n47_generic_local_beside.bf`).
- **Generic methods without an end**: one that calls itself with ever larger types
  is an error at its line (the compiler did not end).

Of upstream's runtime there are: `Platform`'s files, folders, times and processes
(`BfpFile_…`, `BfpFindFileData_…`, `BfpProcess_…`), `Runtime.AddErrorHandler`,
`UnbufferedFileStream`, `FileShare`. `GC.Mark` and the like may be called and do
nothing. Left out: `Windows` (a program that uses it needs its own `#if
BF_PLATFORM_WINDOWS`), memory-mapped files, and `Compiler`'s hooks that run while
a type is made (`IOnTypeInit` of a program's own).

## Programs of several projects

`newbf-driver run DIR` (and `compile`, `dump-…`) of a folder with a
`BeefProj.toml` takes the files of its `src`, and those of each project that its
`Dependencies` name (N46). A dependency is found by its `Path`, by the `Projects`
of the workspace's `BeefSpace.toml`, or as a folder of its name beside this one.
One without a place (`Beefy2D = "*"`) is also sought in the workspaces of the
folders above, and then in the folders that the environment variable `NEWBF_LIBS`
names (with `:` between them), as upstream has its `BeefLibs` (N47):

```sh
NEWBF_LIBS=/path/to/BeefLibs newbf-driver run MyGame
```

In a folder with a `BeefSpace.toml` alone, the `StartupProject` is meant. A folder
with neither is one program, of every `.bf` in it, as before. The names that the
configurations define are read too ("What `#if` knows"); nothing else of them is
yet (the build's options, `Enabled`, `TargetTriple`).

A project sees the members of its own files and of those it depends on, through
any number of steps. So two that do not see each other may add a field, a
property, a method or a constructor of one name to a class, struct or generic
type of a third, and each means its own:

```beef
// Left                                       // Right
extension Shape { public int32 mExtra = 10; } extension Shape { public int32 mExtra = 50; }
```

An object has both. Where a project sees two alike, the one of the project that
depends on the other's is meant (`new int32 Area()`); where neither does, the use
is an error. In a generic method a call with arguments of its `T` also sees what
the projects of the type arguments see (upstream's rule), and the constructor
that an extension adds is the one that its own project's classes run as their
base's. The fields, `this { }` blocks and destructors of every project run, for
everyone. `beef-tests/project-corpus/members` has all of it.

## Threads

`using System.Threading;` (N41; `threads_basic.bf`, `threads_sync.bf`,
`threads_alloc.bf`). As upstream's:

```beef
static int32 sDone;

Thread t = new Thread(new () => { Work(); Interlocked.Increment(ref sDone); });
t.Start(false);    // false: this code deletes `t`
t.Join();
delete t;

new Thread(new => Work).Start();   // deletes itself when it is done

Monitor m = scope .();
using (m.Enter()) { … }            // the thread that is in it may enter again
if (m.TryEnter(50)) { …; m.Exit(); }

WaitEvent e = scope .();
e.Set();        // lets one waiter through; `e.Set(true)`: all, until `Reset`
e.WaitFor(100); // false after 100 ms
```

- The thread owns its delegate and deletes it. `Start()` leaves the thread
  to delete itself, so nothing else may touch it afterwards; `Start(false)`
  leaves it to you. Deleting one of the first kind by hand stops the program,
  as upstream's debug build does, also when it was never started.
- `Main`'s return waits for every thread that is not `IsBackground`, after
  the statics are destroyed (upstream's order). A thread that may outlive
  `Main` must not use a static that has a `~`.
- There is no `lock` statement, as there is none in Beef: `using` a monitor.
- `Interlocked` has `Load`, `Store`, `Exchange`, `CompareExchange(ref x,
  comparand, value)`, `CompareStore`, `Fence`, and `Add`, `Sub`, `And`, `Or`,
  `Xor`, `Nand`, `Min`, `Max`, `Increment`, `Decrement`, which give the new
  value; `ExchangeAdd` and its like give the old one. Any type of 1, 2, 4 or 8
  bytes will do. An ordering may be given; every step is sequentially
  consistent all the same. `Min` and `Max` go by the type's sign (upstream's
  compare any integer as unsigned).
- `[ThreadStatic]` gives each thread a variable that starts as the constant
  the field starts as.
- `Console.WriteLine` writes its line in one piece. The collections, like
  upstream's, are not for several threads at once without a monitor, and
  neither is `gRand`.
- `ThreadPool.QueueUserWorkItem(new () => …)`, and `System.Threading.Tasks`
  (N46, `n46_tasks.bf`): `Task`, and `Task<T>` with `Result` and `ContinueWith`,
  with `Start`, `RunSynchronously` and `Wait(ms)`; a `CancellationTokenSource`
  with its `Token`. The pool's threads are background
  ones. Delegates are given with `new`: who runs one deletes it.
- Not there: `Suspend`, `Resume`, `Abort`, exit notifications.
  `Priority` is kept and not passed on. A `[Comptime]` method can't start a
  thread.

## C symbols the corlib links

A call to a name that resolves to nothing is an error with `file:line`
(`the name 'malloc' does not exist in the current context`); NewBF never
turns it into a call to an outside symbol. Only an `extern` method with a
`[LinkName("sym")]` names a C symbol:

```beef
[LinkName("malloc")] static extern void* malloc(int size);
```

This matters on ROSLIN, whose JIT runs in a static program and resolves
symbols from a fixed table: a symbol missing from that table would fail
only at run time. These are all the symbols the corlib links. The test
`corlib_link_names_are_listed` (in `newbf-corlib`) fails when a corlib
`[LinkName]` names a symbol not listed here, or when a corlib `extern` has
no `[LinkName]`, so adding one is a deliberate change: add it here and to
the ROSLIN table.

<!-- corlib-linkname-begin -->
- `malloc`, `free`, `memset`, `memcpy`, `memmove`, `memcmp` — C library memory (Internal.bf)
- `sqrt`, `sqrtf`, `pow`, `powf`, `fma`, `fmaf`, `floor`, `floorf`, `ceil`, `ceilf`, `round`, `roundf` — libm (Math.bf)
- `sin`, `sinf`, `cos`, `cosf`, `tan`, `tanf`, `atan2`, `atan2f`, `exp`, `expf`, `log`, `logf` — libm (Math.bf)
- `acos`, `acosf`, `asin`, `asinf`, `atan`, `atanf`, `cbrt`, `cbrtf`, `cosh`, `coshf`, `sinh`, `sinhf`, `tanh`, `tanhf`, `log10`, `log10f`, `trunc`, `truncf` — libm (MathMore.bf)
- `newbf_console_write`, `newbf_console_write_line`, `newbf_console_write_error`, `newbf_console_read_byte` — runtime console (Console.bf)
- `newbf_f64_format`, `newbf_f64_parse`, `newbf_f32_parse` — runtime number formatting (Format.bf)
- `newbf_file_open`, `newbf_file_read`, `newbf_file_write`, `newbf_file_close` — runtime files (IO.bf)
- `newbf_file_open_as`, `newbf_file_seek`, `newbf_file_size`, `newbf_file_resize` — a `FileStream`'s runtime (IO.bf)
- `newbf_env_get`, `newbf_env_set`, `newbf_env_entry`, `newbf_exit` — runtime environment (EnvironmentMore.bf)
- `newbf_clock_ticks`, `newbf_clock_offset` — runtime time of day and the local zone (DateTime.bf)
- `newbf_path_move`, `newbf_path_time` — runtime renaming and the time of a file (FileMore.bf, FileTime.bf)
- `newbf_path_readonly`, `newbf_dir_enter` — whether a file may be written, the current directory (FileRest.bf)
- `newbf_path_kind`, `newbf_path_delete`, `newbf_known_path`, `newbf_program_arg`, `newbf_process_id` — runtime paths and the program's arguments (IO.bf, ProgramArgs.bf)
- `newbf_random_64` — runtime random bits (Guid.bf)
- `newbf_tick_micros`, `newbf_sleep_ms` — runtime clock (Diagnostics.bf, Random.bf, Threading.bf)
- `newbf_thread_new`, `newbf_thread_run`, `newbf_thread_join`, `newbf_thread_alive`, `newbf_thread_id`, `newbf_thread_background`, `newbf_thread_release`, `newbf_thread_yield` — runtime threads (Threading.bf)
- `newbf_monitor_new`, `newbf_monitor_enter`, `newbf_monitor_exit`, `newbf_monitor_release` — runtime monitors (Threading.bf)
- `newbf_event_new`, `newbf_event_set`, `newbf_event_reset`, `newbf_event_wait`, `newbf_event_release` — runtime wait events (Threading.bf)
- `newbf_atomic_load`, `newbf_atomic_store`, `newbf_atomic_cas`, `newbf_atomic_rmw`, `newbf_atomic_fence` — runtime atomics (Interlocked.bf)
- `newbf_dir_create`, `newbf_dir_open`, `newbf_dir_next`, `newbf_dir_close` — runtime directories (IO.bf)
- `__newbf_ct_emit` — the comptime emit shim (Compiler.bf)
- `newbf_process_start`, `newbf_process_stream`, `newbf_process_wait`, `newbf_process_kill`, `newbf_process_number`, `newbf_process_free`, `newbf_process_there` — runtime processes (Process.bf)
- `newbf_socket_listen`, `newbf_socket_connect`, `newbf_socket_accept`, `newbf_socket_blocking`, `newbf_socket_recv`, `newbf_socket_send`, `newbf_socket_shutdown`, `newbf_socket_port`, `newbf_socket_free` — runtime TCP (Socket.bf)
<!-- corlib-linkname-end -->

Beside these the compiler itself calls `newbf_alloc`, `newbf_free`, and, in a
program that has threads or thread statics, `newbf_threads_wait` (where `Main`
returns) and `newbf_thread_static` (for each use of a `[ThreadStatic]` field).
`Interlocked` and `newbf_thread_static` are plain calls: no thread-local
storage of the object format and no atomic helper of the C library is used.

**Aggregate statics** (N21, `static_aggregate.bf`): a `static` struct or
fixed-size array field (`static int[8] sArr = .(1, 2);`, `static Pt sP;`)
is a zero-initialized module global, read, written and indexed in place.
`static int[?] sArr = .(1, 2, 3);` takes its length from what is written.

**Custom allocators** (N22, `custom_allocator.bf`). `new:alloc T()` asks
`alloc` for the object's memory: its `AllocObject(TypeInstance type, int
size)` if it has one, else `AllocTyped(Type, int size, int align)`, else
`Alloc(int size, int align)` (that memory is zeroed for you). NewBF then
writes the object header, runs the field initializers and the
constructor, as `new` does. `delete:alloc obj` runs the destructors, then
`alloc.Free(obj)`; `delete:null obj` runs only the destructors. These
objects are the allocator's business: the memory guard never sees them,
while every default `new` is still tracked. `TypeInstance` is `Type`;
`type.InstanceSize` is the object's whole size. Two `Type`s are `==` when
they name the same type.

```beef
GuardAlloc alloc = scope .();
ClassA ca = new:alloc ClassA();
delete:alloc ca;
```

Since N23 an allocator held as an interface (`IRawAllocator a`,
`ITypedAllocator t`) is called through its slots, `new:alloc T[n]*` asks
`Alloc(size, align)`, and `new:this`/`delete:this` use the class's own
`Alloc`/`Free` (`iface_allocator.bf`). A qualifier that is no allocator, an
allocator with no method for the allocation (an array `new:alloc T[n]`), or
a `delete:alloc` with no `Free(void*)` is an error: NewBF never falls back
to the default heap. A mixin that gives the memory (`new:ScopedAlloc! T()`) and
an allocator that is a struct will do, too. `new` gives memory on a multiple of
16, so a field with `[Align(32)]` is on one of 32 only where the allocator's is.

Since N24 the corlib has `Span<T>` (a pointer and a length; built from
`.(ptr, n)` or a `T[]`), and `foreach` runs over a fixed-size array or a
span in place: `for (var x in ref a)` binds each element itself and `@x` is
the index (`foreach_sized_array.bf`, `foreach_span_params.bf`). `params
Span<T>` packs the call's arguments into a span. A value that is itself an
enumerator (a constrained `TEnumerator`) iterates in place
(`foreach_constrained_enum.bf`). Pointer arithmetic steps by elements:
`p + 1` on an `int32*` moves 4 bytes and `p - q` counts elements
(`ptr_arith_elems.bf`; it used to move bytes). A delegate-typed field
(`Action mAct;`) is called as `mAct()`, takes a lambda that captures
`this`, and is deleted with its closure (`delegate_field.bf`). So is a field typed by a delegate type parameter
(`F mAction` with `where F : delegate void()`).

`typeof(A) == typeof(B)` is decided at compile time (`decltype(e)` is the
type of `e`; `typeof_compare.bf`). N32: every primitive, value struct and
enum named in a `typeof` has its own `Type` (name, `Size`, `IsPrimitive`,
`IsUnion`, `IsEnum`, `IsValueType`), emitted only for the types a program
names (`reflect_value_types.bf`). `int` and `int64` are one type in NewBF,
so they share one `Type` (named `int`). These Types carry no fields or
methods.

**Switches and loops** (N22). `fallthrough;` continues into the next arm's
body (`switch_fallthrough.bf`); in the last arm it is an error. `break
LABEL` and `continue LABEL` target the loop or switch written after
`LABEL:`, and `break`/`continue` run the `defer`s of the blocks they leave
(`labeled_break_defer.bf`). `int[?] a = .(1, 2, 3)` (a field, static or
not, or a local) takes its length from the initializer.

**Boxing a struct to an interface** (N23, `struct_iface_box.bf`). A value
struct passed or assigned where one of its interfaces is expected is copied
into a box on the stack, as upstream boxes implicitly, and calls through the
interface reach the struct's methods. The box is a copy: changing the
struct later does not change it. A struct whose method returns a struct
where the interface returns an interface (`GetEnumerator()` returning a
struct enumerator for `IEnumerable<T>`) does not box to that interface yet.
Dictionary's enumerator is an `IEnumerator<(K key, V value)>` (N36), and
`Dictionary<K, V>.Enumerator` names it, also as a type argument.

**Types nested in a generic type** (N36, `nested_in_generic.bf`): one that
uses the outer type's parameters becomes a generic type of its own in a
source pre-pass (`nested_lift.rs`), so `Outer<int>.Cursor` is one type
wherever it stands, also as a type argument. Where another generic type has
the same name and number of parameters it is called `Outer__Cursor`, which
shows in its type name. A `for` runs over an enumerator that only has
`GetNext`. `NEWBF_SRC_DUMP=1` prints the program's files as the pre-passes
left them.

**`f().P`** (N36, `rvalue_base_once.bf`): the object of a property read, a
property assignment or `++` is evaluated once.

```beef
static int Total(IShape s) { return s.Area() + s.Scale(10); }
Rect r = .(3, 4);
if (Total(r) != 132) { bad |= 1; }
```

**Values in an `Object`** (N36, `boxing_object.bf`): a number, a `bool`, an
enum, a struct, a tuple or a delegate given to an `Object` is boxed with its
type, by value. `o is T`, `o as T?`, `(T)o` (which stops the program when `o`
holds something else), `(.)o` and `o.GetType()` tell it; `o is delegate
int(int)` compares signatures; a `T?` is boxed as its value or as null. A
struct's box answers its interfaces: `(IFace)o`. The box is on the stack of
the method, so returning one is an error: `new box v` makes one the program
deletes, `scope box v` one that goes with the scope. `o.ToString(s)` and
`o.GetHashCode()` call the method of the object's class or of the value's
type; an enum gives its case's name.

**`ref` parameters of a lambda** (N36, `lambda_ref_params.bf`) come from the
delegate type it is given to. Where a lambda is put straight into a field or
returned, and two function types differ only in what is behind a pointer
(`ref int`, `ref float`, `char8*`), NewBF reports an error: give the lambda
to a local of the type first.

**Delegates** (N36, `delegate_equal_method_scope.bf`): two closures of one
lambda are equal when they captured equal values. `scope::` in an inner
block or a loop lives until the method returns, each round's object of it.

**`in` parameters** (N36, `in_params_by_ref.bf`) are the caller's variable,
not a copy: the method sees, through `&p`, the same address. A struct of more
than three fields or with a fixed-size array goes the same way where the
method takes its address, unless the method has a `[CallingConvention]`. So do
calls through a vtable, an interface, a `function` and a delegate (N38,
`by_addr_indirect.bf`).

**Events** (N23, N46; `event_add_invoker.bf`, `n46_events.bf`). A handler may add
and remove handlers, itself too, while the event is called: those added are
called in the same round, as upstream, and those removed are not called any more. `e.Add(f)` and `e.Remove(f)` are
`e += f` and `e -= f`. `=> obj`, with `obj` an object whose class has an
`Invoke()` method, binds a delegate to `obj.Invoke`, and an event is passed as a delegate the same
way (`DoIt(=> sEvt)` or `=> sEvt.Invoke`).

**Text of values** (N37, `cross_enums.bf`, `number_formats.bf`): `{}` and
`$"{v}"` of an enum give its case's name (its number when no case has it),
of a `char8` the character, of a tuple or a struct its `ToString`, of null
"null". Number formats are upstream's: `D4`, `X2`, `F2`, `N0`, `P1`, `E3`,
and patterns such as `0.00` and `#,##0.##`. A format NewBF does not know, a
`{}` with no argument and a brace left open stop the program, as upstream's
do; they used to print something else.

**`defer`** (N37, `defer_scopes.bf`): `defer` runs at the end of its block,
`defer::` at the end of the method (in a loop, once for each time it was
reached, the last first). The receiver, the arguments and what `delete`
names are read where the `defer` stands. `defer::` inside a deferred
statement is an error.

**`using (let x = …) { }`** (N37, `using_scopes.bf`) calls `x.Dispose()` when
the statement is left, by any way.

**Boxes** (N37, `box_loops.bf`): each round of a loop makes a box of its own.
A box still ends with the method that made it, as upstream's do, so one kept
in a field or returned through a variable is not valid after it: the memory
guard then stops the program and names the line that made it. `new box v`
makes one that lasts.

**Constructors** (N37, `cross_order.bf`): a class's field initializers and
`this { }` blocks run first, then its base's and the base's constructor, then
its own, as upstream. `static this()` runs before `Main`, after the static
initializers; `static ~this()` and the `~` of static fields run when `Main`
returns, the last type first (`static_ctors.bf`).

**Hidden and overloaded methods** (N37, `virtual_overloads.bf`,
`iface_overloads.bf`, `iface_properties.bf`, `arrays_given.bf`): each overload
of a `virtual` or interface method has a slot of its own; a method marked
`new` does not override; properties, indexers and default methods of an
interface, and those of the interfaces it inherits, are called through it.

**Number widths** (N37, `int_widths.bf`, `field_inits.bf`, `loop_types.bf`):
the result of an operator has the width upstream gives it, a field
initializer is converted to the field's type (`double r = 1;`), and a loop
variable has its declared type (`for (int32 x in list)`). `var n;` where `n`
is a parameter or a local makes a copy that can be changed
(`cross_numbers.bf`).

`int[0]` is an empty fixed-size array (N23, `sized_zero_len.bf`). A
`foreach` over a collection NewBF cannot iterate is an error (N23); it used
to skip the body. That includes a fixed-size array (`int[3]`), a `params
Span<T>` and a value of a generic type constrained to `IEnumerator<T>`: index
a fixed-size array with `for (int i < a.Count)`.

**String literals** (N38, `string_literal_objects.bf`): every `"abc"` in a
program is one constant object, so `"abc" === "abc"`. A program that deletes or
changes one stops with a message: write `new String("abc")`.

**Index checks** (N38): the debug driver's `run` checks `a[i]` in the program's
own code on a `T[]`, a fixed-size array, a `List`, a `Span`, a `String` and a
`StringView`, and stops with the index, the length, the file and the line. The
release driver and `compile` do not; `NEWBF_CHECKS=1` and `NEWBF_CHECKS=0` turn
the checks on and off anywhere. A pointer has no length and is not checked.

**Conversions** (N38, `object_is_no_number.bf`): a fraction or a number its
type has no room for goes into an integer only with a cast, and an object into
none. An overload that cannot take an argument comes after those that can.

**Overloads by what is pointed at** (N38, `overload_by_pointee.bf`): `Get(ref
int32)`, `Get(ref float)` and the same for `out`, `T*` and `T[]` are different
methods, chosen by the argument. The address of one type of number is never
taken for that of another.

**Loops** (N38, `foreach_enumerator_name.bf`): `@x` is the enumerator of `for
(let x in list)` (`@x.Index`), and `for (var x in ref list)` gives places.

**A `.Err` that is unwrapped** (N38): `r.Value` and `r.Get()` of an error stop
the program.

**`BumpAllocator`** (N38, `corlib_bump_random_path.bf`): `new:bump T()` in
memory that goes back all at once. `delete:null obj` runs the destructor of the
object's own class and frees nothing.

**What upstream refuses** (N39, `beef-tests/refuse-corpus/`): before the
lowering, a pass reads the types as they are written, and refuses with a
message, the file and the line:

- a value in a place of another type: a `String` as an `int`, `s += 4`,
  `if (1)`, a pointer as an integer and one kind of pointer as another without
  a cast, `Derived d = base;`, an `int` in an `int32` without a cast;
- a change to a `let`, a `readonly` field, a `const` or a parameter;
- a `private` or `protected` member from outside (`[Friend]` and `[NoExtension]`
  as upstream);
- a method that can end without its `return`, a variable read before it has a
  value, a `switch` on an enum that leaves out a case;
- an interface member or an `abstract` method left out, `new` of an abstract
  class, a name that is no type, or a type argument too many.

What the pass cannot tell the type of, it says nothing about.

**Casts are checked** (N39, `guard-corpus/wrong_cast.bf`): with the memory
guard on, `(Dog)animal` of an object that is no `Dog` stops the program with
the type and the line. `(String)o` of a boxed number does too. Without the
guard a cast is not checked, as in upstream's release builds.

**Overloads** (N39, `overload_generic_best.bf`): an ordinary method is taken
before a generic one of the same name. Generic methods that differ only in
their `where` clauses are told apart by them, also as extension methods
(`overload_where.bf`), and a type argument may come from what a list goes over
(`where TList : IEnumerable<T>`) or from what a lambda gives.

**Sort and compare** (N39, `sort_and_compare.bf`): `list.Sort()` of numbers, of
`String`s and of anything with `operator<=>`, `list.Sort(scope (a, b) => …)`,
`Array.Sort(array, …)`, `String.Compare`, and `<`, `<=`, `>`, `>=` and `<=>` on
strings, by their characters. Both sorts keep equal items in their order.

**Printing** (N39, `enum_names_bound.bf`, `print_objects.bf`): an enum value prints its
case name wherever it came from: `let` in a pattern, a tuple taken apart, an
`out` argument, a delegate. `Console.WriteLine` takes an object, `null`, a
struct, a tuple, an array, a `List` and a `Type`.

**Small forms** (N39, `small_forms.bf`): `for (ref int x in ref list)`, `for
(let c in text)` over a `String` or a `StringView` (its `char8`s; upstream
wants `text.RawChars`), `for (let x in int[](4, 5))`; `case 0...5:`, `case let n
when n > 3:`, `case (3, let z):`, and the same after `x case`; `var a = 1, b =
2;`; `int P { get; set; } = 8;` and `String S { get; } = new String() ~ delete
_;`; `text[1...3]`, `text[^1]`; `Vec v = .(1, 2) + .(3, 4);`.

**N40: ordinary programs.** Each of these has programs in the run corpus
(`valid_*.bf`, `ordinary_programs_*.bf`, and the ones named).

- *Strings as upstream's.* `s.Substring(a, n)` is a `StringView` of the
  string's own characters, `s.Replace(a, b)` changes the string in place,
  and `s.Split(',')` (characters, a text, a count, `.RemoveEmptyEntries`) is
  an enumerator of views: `for (let part in s.Split(','))`. A `bool` is
  written `True` or `False`. `String` and `StringView` have upstream's
  constructors.
- *Numbers.* `int64` is a type of its own, apart from `int`; so are `uint64`
  and `uint`, characters and enums, as type arguments and in overloads
  (`overload_same_number.bf`). A literal takes the smallest overload it fits.
  `4U` is a `uint`, `4L` an `int64`, `4UL` a `uint64`, `2f` a `float` and
  `2d` a `double`; where another whole type is wanted that holds it, it is
  that (`n43_suffixes.bf`). So `uint32 m = ~8;` and `m &= ~8;` are right.
  `u + 1` of a `uint8` or `uint32` goes round where nothing wider is wanted;
  `let d = u - 1;` is an `int16` or an `int64`, as upstream has it
  (`n43_unary_consts.bf`).
- *Before a value.* A variable is not read before it has a value, and nothing
  is written through it: `Node n; n.mV = 1;` and `int[] a; a[0] = 1;` are
  refused, and a struct or an `int[2]` may be filled in part by part. A
  lambda without `[&]` copies what it reads, which has its value by then.
- *Null-conditional.* `a?.x` of a value type is a `T?`, so `int n = a?.x;`
  is an error and `a?.x ?? 0` is right. `a?.b.c` stops at a null `a`; `a` is
  evaluated once (`null_conditional_chains.bf`). `??` on what is never null
  is an error.
- *Arrays* have `CopyTo`, `IndexOf`, `Contains` and `SetAll`
  (`array_methods.bf`), can be elements of lists, dictionaries and arrays
  (`array_in_element.bf`), and go to a generic method that takes an
  `IEnumerable<T>` (`arrays_as_sequences.bf`). Every place of an array with
  several dimensions is checked by itself.
- *Generic code.* Extension methods of generic types chain, as BeefLinq
  writes them: `list.Where(…).Select(…).ToList(…)` (`generic_chains.bf`),
  with `decltype(default(T).GetEnumerator())`. `F<int, ?>` and `F<int...>`
  leave the rest to be found (`named_type_args.bf`); two generic types may
  differ only in their number of parameters (`generics_of_one_name.bf`);
  `Self` and `SelfOuter`; a lambda in generic code is made for each set of
  types. A type argument that does not meet a `where` is an error at the
  call.
- *Delegates and functions.* A delegate type may be declared in a class and
  held by a property; a lambda, a method or a local goes into a `function`
  field (`fn_field_assign.bf`); a `function` is C's pointer, so one from
  `dlsym` can be called and ours can be given to C (`fn_c_pointer.bf`); the
  arguments of a delegate may be `let x` and `var x`
  (`out_of_delegates.bf`). An untyped lambda (`var f = (a) => a;`) is an
  error.
- *Making things.* `new int`, `new int(5)`, `new S() { a = 1 }` of a struct
  (`pointers_made.bf`); `params` in constructors
  (`params_in_constructors.bf`); fields and the values of properties are set
  in the order they are written, the derived class's first
  (`field_init_order.bf`).
- *Enums.* Operators of an enum's own (`enum_operators.bf`), `Enum.Parse<E>`,
  `Enum.GetValues<E>()`, cases that hold lists, dictionaries and arrays or
  their own enum (`enums_of_collections.bf`).
- *Names.* A type is found through the `using`s of its own namespace, and
  an extension method only where its namespace is seen
  (`extensions_by_namespace.bf`, `names_in_two_namespaces.bf`). A property
  written for an interface (`int IFace.V => 3;`) is another one than the
  type's own (`explicit_properties.bf`).
- *Mixins* see the caller's names first, and may be given by another
  mixin's arguments (`mixin_arguments.bf`). `[CRepr]`, `[Packed]` and
  `[Align(n)]` set a struct's layout.
- *Corlib:* `Queue<T>`, `IDisposable`, `Array.Copy`, more of `Math`,
  `List`, `Dictionary` and `String`, `Compiler.CallerFilePath`,
  `CallerLineNum` and `CallerMemberName` as default arguments,
  `Environment.TickCount`. `Dictionary.Add` of a key that is there stops the
  program. A type that upstream's corlib has and ours has not is said to be
  missing by name.
- *Errors* are said once: a name, member or method that is not there is
  named with its type, and what follows from it on other lines is left out
  (`refuse-corpus/said_once.bf`, `no_member.bf`).

**What is not checked** (N39). The check of types speaks only where it is sure:
an expression whose type it cannot work out is left alone, as is the body of a
generic method once its types are put in. A cast to the wrong class and an index
past the end stop a program only where the memory guard is on.

## Not yet (write it another way, or expect a diagnostic)

- **Keywords cannot be names.** Beef reserves every keyword, so `bool
  append` is an error. Upstream's corlib writes `doAppend`.
- **Inference of generic type arguments** reads only simple arguments:
  literals, locals and parameters, `var` locals initialized from those,
  `ref`/`out`, casts, `recv.M()` by M's return type, a type argument of
  a parameter's generic type (`Dictionary<K, V> d`), a lambda for a bare
  `F` with `where F : delegate void()` (N22), and `T` of `delegate void(T
  v) dlg` from a delegate local's declared type (N22,
  `generic_infer_delegate.bf`), `T` of `IGet<T> g` from the interfaces an
  argument's class or struct implements, and a type parameter that only a
  `where TL : ISrc<TSource>` clause names, from `TL`'s (N23,
  `struct_iface_box.bf`). Not from `params T[C]`. A generic extension
  method called on its receiver (`x.Pick(5, false)`, `a.SumWith(b)`)
  infers with the receiver first when exactly one type declares it
  (N25, `generic_ext_receiver.bf`); otherwise write `Ext.M(x, …)`. A type argument that appears in no parameter (`R Make<R>()`)
  must always be written out.
- **A bare `.Case`** whose enum cannot be told from the source (no declared
  type, return type, other `==` operand or `Result<T, E>` argument), and
  whose name belongs to more than one enum, is an "ambiguous" error. Write
  it qualified: `FileOpenError.NotFound`.
- **Object initializers** take fields, settable properties and `Add`
  entries (`.() { mB = 345, ValC = 456, 567.8f, 789 }`,
  `default_params_initializer.bf`), `[k] = v`, and blocks and member
  declarations (N34 above). Anything else is a diagnostic.
- **Default parameter values** (`F(int a, int b = 5)`, then `F(1)`) work for
  methods and constructors. The default is re-read from its source text at
  each call, so it should be a constant or a static name.
- **`get mut` / `M() mut` overloads** (N21): a `mut` accessor or method
  beside a plain one is chosen on a mutable receiver (a local not bound by
  `let`, `this`, a bare field, a field of one, an element); the plain one on
  a `let` local or an rvalue. A struct-typed *parameter* cannot
  change (N43). A `ref` auto-property (`ref T P { get mut; set
  mut; }`) is stored as a plain field. `[SkipCall]` on a computed property
  makes its reads the type's default. `[SkipCall]` on a method (N22) skips
  its body, so a call yields the return type's default; the call's
  arguments are still evaluated (`sized_infer_skipcall.bf`).
- A derived **value struct**'s constructor runs its bases' parameterless
  constructors first unless it has an explicit `: base(…)`/`: this(…)`
  (N21); a value struct that declares no constructor runs none.
- **Local functions** whose body names a local of their own block must be
  declared before the first call reaches them (directly or through a
  sibling): otherwise that local would not exist yet, and NewBF reports an
  error.
- **`=> M` of an instance method** is decided for a local's initializer and
  for a method argument. `mut S this` in a `function` type is taken as a
  copy, like `S this`.
- **`Object`**: an array does not go into one (an error; it has no header here).
- **Refused or not found, though valid** (each tried at the end of N46):
  - `new E(5)` of an enum's own constructor (`E(5)` and `.(5)` work); a `mut`
    generic method of an enum whose cases have no values;
  - `x++` of an enum's own operator as a value, where `x` calls something;
  - an `Object` in a `(int, Object)?` or a `Result` of a tuple, from `(1, "a")`;
  - an array in an `Object`; Beef's own methods that end in `...`;
  - `AppendF(culture, "{}", x)`;
  - the reflection that upstream's own tests of it ask for: constructors in `GetMethods()`, `GetCustomAttributes()` without a type,
    const arguments by `GetGenericArg`, `GetGenericArgType` of a method;
  - a generic type or method used with both arrays and pointers that prints its
    `T`;
  - `F(v)` of a `T v` beside an `F` for a tuple, a `List<T>`, an array or a
    pointer, in an instance where `T` is that;
  - a nested type by an alias of the type around it (`Outer<char8>.A.Inner`).

- **Of several projects** (N46): a mixin, an operator or an indexer that two
  projects add to one type with the same parameters, and two types of one name
  in two projects, are errors, as is a generic method of which two projects
  declare one each where only an instance tells which is meant.
- **Upstream refuses them too**: `GetHashCode()` of an enum whose cases have
  values and that declares none, `int* p = scope .(7)`, a tuple as a key of a `Dictionary` (a struct with
  `GetHashCode` can be one), and `break LABEL` of a block that is no loop or
  `switch`.
- **`case let i as int`** is an error that says so (it compiled before N40 and
  was never true).
- **`[Bitfield]`**: positions `Auto`, `Bits`, `BitsAt`, `ValueRange`
  and their `…Rev`/`…At` forms work; `BitRange` and `ValueRangeAt` do not
  (the property is left out, so a use is a "no member" error). The setter
  does not check a `ValueRange`, as upstream's debug build does.
- **`using static`** applies in its own file (N21); a generic target
  (`using static A.B<int>;`) is ignored.
- **Namespaces** (N21): a type's full name includes its namespace, so two
  types with one name in two namespaces are two types
  (`namespace_same_name.bf`). A clashing name resolves from the current
  type outward, then the enclosing namespaces, then the `using`s of the
  enclosing namespace blocks of the same file, then the top level; `NsA.Foo`
  names either. One of the clashing types (one in no namespace, else the
  first declared) keeps the plain symbol prefix (`Foo.`); the others use
  their full name (`NsB.Foo.`). Names that do not clash resolve as before:
  a leading namespace in an expression is dropped. `System` and its
  sub-namespaces are the root namespace (NewBF's corlib is declared there).
- **A program's own types named like the corlib's** (N36,
  `user_types_corlib_names.bf`, `user_types_namespaced.bf`): `class Pool`,
  `struct Range`, `class List<T>`, `enum Type`, at the top level, in a
  namespace or nested. The program means its own; the corlib's code and the
  compiler's uses (`String` for a literal, `Range` for `0..<n`) stay on the
  corlib's, which the program reaches as `System.Pool`,
  `System.Collections.List<int>`. A source pre-pass (`user_types.rs`) gives
  such a type a name of its own inside the compiler (`Pool__nbuser1`, which
  symbols and the debugger show); type names, `nameof` and diagnostics show
  `Pool`.
- **A member named like a type** (`Tank Tank { get; set; }`; N36): in
  `Tank.x` the name is the member's unless `x` is a static of the type.
- **A call to an unknown name is an error**, also on Windows. Declare a C
  function with `[LinkName("sym")] static extern …` (see "C symbols the
  corlib links").
- **Targets**: macOS arm64 (the JIT and AOT) and Windows x64. Static Linux
  musl binaries for ROSLIN are the goal. See `PLAN.md` and the journals in
  `docs/journals/` for the current state.
