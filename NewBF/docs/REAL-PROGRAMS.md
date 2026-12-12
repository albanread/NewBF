# Real programs

Upstream Beef programs compiled by NewBF, and what each stops on. They are read
from a checkout of the upstream repository; nothing of them is copied here. The
counts are the errors `newbf-driver dump-ir <folder>` reports, before job N38 and
after job N39 (12 December 2026).

| Program | Files taken | Before | Now | What it stops on | Kind |
|---|---|---:|---:|---|---|
| RandoCode | `BeefTools/RandoCode/src`, with Beefy2D's `StructuredData.bf` and `DisposeProxy.bf` | 97 | 0 | Nothing. It compiles to a native program, reads its configuration, and writes the 5,377 types (1.46 million lines) `Test001.toml` asks for. With the count cut to 40 types, NewBF compiles what it wrote (65 files, 15,680 lines) without an error. | works |
| RandoCode alone | `BeefTools/RandoCode/src` | 97 | 25 | `StructuredData`, which is in Beefy2D, not corlib | another project |
| DocPrep | `BeefTools/DocPrep/src` | 25 | 0 | Compiles. The link stops on the compiler's own library, which the program calls to read the sources (`BfSystem_*`, `BfPassInstance_*`). | platform binding |
| BeefLinq | `IDEHelper/Tests/BeefLinq/src/src` | 0 | 0 | Nothing while its methods are not called: they are all generic. | works |
| BeefLinq with its tests | the same, `…/src/test/src` and a `Test` class | 275 | 356 | The type of what `Where` and `Select` give, `decltype(default(TCollection).GetEnumerator())`: the next call in a chain has nothing to go by. Overloads by `where` and a lambda's result are found since N39. The count rose because two lines that did not parse had hidden what was behind them | language gap |
| WasmLaunch | `BeefTools/WasmLaunch/src` | 50 | 40 | `SpawnedProcess`, `ProcessStartInfo`, `Process`, `Platform.BfpProcess_*`, `Socket`, `Windows.MessageBoxA` | platform binding |
| BeefCon | `BeefTools/BeefCon/src` | 98 | 104 | `NamedPipe`, `SpawnedProcess`, `Windows.*`, `WinNativeConsoleProvider` (Windows only) and Beefy2D's `KeyCode` and console provider | platform binding, another project |

## Mended for them in N38

Language: a store through `p++`; `let` in a parenthesised operand of `&&`; a
`case` without its dot in the enum's own method; `new => Method`; a captured
pointer in a local function; `ref list.Back`; `_ = e`; `@x` and `in ref` in a
`for`; `Main(String[] args)`; overloads that differ only in what a `ref` or a
pointer points at; objects given as `params args` to a format.

Library: `BumpAllocator`, `Random` (upstream's numbers for a seed), `Path`,
`Stopwatch`, `File` and `Directory` calls, `String.StartsWith(…,
StringComparison)`, `String.Reserve`, `List.Reserve`, `Dictionary.TryAdd(key, out
K*, out V*)`, and format strings given as a `StringView`.

WasmLaunch, BeefCon and RandoCode alone have a few errors more than in N38: an
unknown type is now named where it is declared, too. RandoCode with Beefy2D's
two files writes the same program as before, but for the order of `using` lines,
which changes from run to run.

## Next

1. Work out `decltype(default(TCollection).GetEnumerator())` in the check of
   types, so that BeefLinq's chains (`Where(…).Select(…).ToList()`) resolve.
2. `SpawnedProcess`, `ProcessStartInfo` and `Process.WaitFor` over
   `posix_spawn`: 31 of WasmLaunch's 38 errors.
3. `Socket` (`Init`, `Connect`).
