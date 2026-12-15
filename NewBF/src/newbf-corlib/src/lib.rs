//! `newbf-corlib` — the NewBF standard library.
//!
//! Holds the Beef-side standard library as runnable `.bf` source (ported
//! from `E:\beef\BeefLibs\corlib\src\`), compiled by our own compiler —
//! *not* compiler bootstrap. The `System` namespace: `Object`,
//! `ValueType`, `Type`, `String`, the collections, `Math`, `Result`,
//! reflection, IO, threading, and the allocator interfaces.
//!
//! The `.bf` sources live under `bf/` (added during the corlib port,
//! SPRINTS.md Sprint 28+); this crate is the thin Rust shim that locates
//! and registers them with the driver.

/// The standard-library prelude: `(filename, source)` for each `bf/*.bf`,
/// embedded at compile time. The compiler prepends these (parsed) before the
/// user's program and lowers them together — composed at the AST, lowered once
/// (see `docs/STDLIB.md`). Order is dependency-respecting (lowest layer first).
pub fn prelude() -> &'static [(&'static str, &'static str)] {
    &[
        ("Internal.bf", include_str!("../bf/Internal.bf")),
        ("String.bf", include_str!("../bf/String.bf")),
        // N27: System.StringView, a pointer and length (after String).
        ("StringView.bf", include_str!("../bf/StringView.bf")),
        // N40: the parts of them, of List, of Dictionary and of Math that few
        // programs name.
        ("TextMore.bf", include_str!("../bf/TextMore.bf")),
        ("StringBytes.bf", include_str!("../bf/StringBytes.bf")),
        ("TrimChar.bf", include_str!("../bf/TrimChar.bf")),
        ("Primitives.bf", include_str!("../bf/Primitives.bf")),
        // N27: System.Interop's C type aliases (c_int, c_long, …).
        ("Interop.bf", include_str!("../bf/Interop.bf")),
        ("Format.bf", include_str!("../bf/Format.bf")),
        ("FormatMore.bf", include_str!("../bf/FormatMore.bf")),
        ("FormatObjects.bf", include_str!("../bf/FormatObjects.bf")),
        // N41: IFormattable.
        ("FormatOwn.bf", include_str!("../bf/FormatOwn.bf")),
        ("Culture.bf", include_str!("../bf/Culture.bf")),
        ("Equatable.bf", include_str!("../bf/Equatable.bf")),
        // System.Reflection.FieldInfo — a reflected field's metadata (RF-T6). A
        // value `struct` whose layout mirrors the emitted `%struct.FieldInfo`.
        // `Type.mFields` is `FieldInfo*`, so it must register BEFORE `Type.bf`.
        ("FieldInfo.bf", include_str!("../bf/FieldInfo.bf")),
        // System.Reflection.MethodInfo — a reflected method's metadata (RF-T7). A
        // value `struct` whose layout mirrors the emitted `%struct.MethodInfo`.
        // `Type.mMethods` is `MethodInfo*`, so it must register BEFORE `Type.bf`.
        ("MethodInfo.bf", include_str!("../bf/MethodInfo.bf")),
        // System.Reflection.AttributeInfo — a reflected custom attribute's
        // metadata (CA-T2). A value `struct` whose layout mirrors the emitted
        // `%struct.AttributeInfo` ({i32, i32, ptr}). `Type.mAttributes` is
        // `AttributeInfo*`, so it MUST register BEFORE `Type.bf`.
        ("AttributeInfo.bf", include_str!("../bf/AttributeInfo.bf")),
        // System.Attribute — the conventional base class for user attribute types
        // (CA-T2). An empty `class` (NOT a struct — must resolve to `IrType::Ref`
        // for a `: Attribute` base clause to be recorded). No corlib dependents,
        // so order is free; placed here before any user code.
        ("Attribute.bf", include_str!("../bf/Attribute.bf")),
        // System.Type — the reflection metatype (RF-T4). A value `struct` whose
        // layout mirrors the emitted `%struct.Type`; uses `char8*` + `FieldInfo`
        // + `MethodInfo`, so it lands after Internal/String/FieldInfo/MethodInfo
        // and before any consumer.
        ("Type.bf", include_str!("../bf/Type.bf")),
        // System.Reflection stubs (RF-T7): the `BindingFlags` flag-enum stub,
        // plus a doc note reconciling the global metatype `MethodInfo` as the
        // facade's `System.Reflection.MethodInfo` (simple-name dedup would drop a
        // namespaced redeclaration). Rides the prelude; no consumer in v1.
        ("Reflection.bf", include_str!("../bf/Reflection.bf")),
        // N38: the fields and methods of a type at run time, and `Variant`.
        ("Reflect.bf", include_str!("../bf/Reflect.bf")),
        ("CustomAttributes.bf", include_str!("../bf/CustomAttributes.bf")),
        // System.Compiler — the comptime emission surface (comptime-breadth
        // §3.2, CB-T3). A `static class` whose `EmitTypeBody(text)` call sema
        // rewrites to the `__newbf_ct_emit` host shim; rides the prelude like
        // Type.bf (a duplicate corpus `Compiler` is skipped at registration).
        ("Compiler.bf", include_str!("../bf/Compiler.bf")),
        ("TypeCode.bf", include_str!("../bf/TypeCode.bf")),
        ("CompilerMore.bf", include_str!("../bf/CompilerMore.bf")),
        ("Console.bf", include_str!("../bf/Console.bf")),
        ("Allocator.bf", include_str!("../bf/Allocator.bf")),
        ("Pool.bf", include_str!("../bf/Pool.bf")),
        ("Handle.bf", include_str!("../bf/Handle.bf")),
        // System.Collections.IEnumerator<T> / IEnumerable<T> (N3) — the
        // upstream interface pair (MIT, BeefyTech). Before List.bf, whose
        // `List<T> : IEnumerable<T>` names it; `Result<T>` (its GetNext return)
        // resolves by name regardless of prelude order.
        ("IEnumerator.bf", include_str!("../bf/IEnumerator.bf")),
        ("List.bf", include_str!("../bf/List.bf")),
        ("ListMore.bf", include_str!("../bf/ListMore.bf")),
        ("ListFrom.bf", include_str!("../bf/ListFrom.bf")),
        // N6: Dictionary<K, V> (upstream's API, open addressing).
        ("Dictionary.bf", include_str!("../bf/Dictionary.bf")),
        ("DictionaryMore.bf", include_str!("../bf/DictionaryMore.bf")),
        ("DictionaryAlt.bf", include_str!("../bf/DictionaryAlt.bf")),
        ("HashSet.bf", include_str!("../bf/HashSet.bf")),
        // N40: Queue<T> (upstream's API).
        ("IDisposable.bf", include_str!("../bf/IDisposable.bf")),
        ("Queue.bf", include_str!("../bf/Queue.bf")),
        ("SplitList.bf", include_str!("../bf/SplitList.bf")),
        // N29: upstream's global container mixins (`ClearAndDeleteItems!`).
        ("Mixins.bf", include_str!("../bf/Mixins.bf")),
        ("ScopeCStr.bf", include_str!("../bf/ScopeCStr.bf")),
        ("MethodApply.bf", include_str!("../bf/MethodApply.bf")),
        ("IO.bf", include_str!("../bf/IO.bf")),
        ("FileMore.bf", include_str!("../bf/FileMore.bf")),
        ("PathMore.bf", include_str!("../bf/PathMore.bf")),
        ("TextRest.bf", include_str!("../bf/TextRest.bf")),
        ("FileTime.bf", include_str!("../bf/FileTime.bf")),
        ("MemoryStream.bf", include_str!("../bf/MemoryStream.bf")),
        // N44.
        ("StringStream.bf", include_str!("../bf/StringStream.bf")),
        ("ConsoleIn.bf", include_str!("../bf/ConsoleIn.bf")),
        ("OperatingSystem.bf", include_str!("../bf/OperatingSystem.bf")),
        ("Guid.bf", include_str!("../bf/Guid.bf")),
        ("Lazy.bf", include_str!("../bf/Lazy.bf")),
        ("RuntimeMore.bf", include_str!("../bf/RuntimeMore.bf")),
        ("TimeSpan.bf", include_str!("../bf/TimeSpan.bf")),
        // N42: the time of day; the environment's variables.
        ("DateTime.bf", include_str!("../bf/DateTime.bf")),
        ("StopwatchSpan.bf", include_str!("../bf/StopwatchSpan.bf")),
        ("EnvironmentMore.bf", include_str!("../bf/EnvironmentMore.bf")),
        // N4, N46: what an `event` holds.
        ("Delegate.bf", include_str!("../bf/Delegate.bf")),
        ("DelegateMore.bf", include_str!("../bf/DelegateMore.bf")),
        ("TypeInstance.bf", include_str!("../bf/TypeInstance.bf")),
        // N6: Action / Action<T…> / Func<…> / Predicate<T> (generic delegates).
        ("Func.bf", include_str!("../bf/Func.bf")),
        ("Probe.bf", include_str!("../bf/Probe.bf")),
        ("Option.bf", include_str!("../bf/Option.bf")),
        ("Nullable.bf", include_str!("../bf/Nullable.bf")),
        // System.Result<T,E> / Result<T> — the canonical Result ADT (MX-T5,
        // mixins.md §3.7). A generic layoutable payload enum with `Unwrap`/`Value`
        // (`.Err → default`, NO FatalError in v1). Monomorph keys are by simple
        // name, so this is the one `Result` the whole corpus resolves to; corpus
        // fixtures USE it (like `Option`) rather than re-declaring it. MX-T6's
        // `Try!` builds on this type.
        ("Result.bf", include_str!("../bf/Result.bf")),
        ("Math.bf", include_str!("../bf/Math.bf")),
        ("MathMore.bf", include_str!("../bf/MathMore.bf")),
        ("EnumNames.bf", include_str!("../bf/EnumNames.bf")),
        // N24: System.Span<T> (upstream port). Before it, `Span<T>` named
        // nothing and lowered to a bare pointer.
        ("Span.bf", include_str!("../bf/Span.bf")),
        // N31: System.Range / ClosedRange (upstream port): `a..<b` and
        // `a...b` as values (fields, parameters, `.Contains`).
        ("Range.bf", include_str!("../bf/Range.bf")),
        // N32: System.Index / IndexRange: `^n` and slices.
        ("Index.bf", include_str!("../bf/Index.bf")),
        // N32: System.Runtime (Assert, FatalError).
        ("Runtime.bf", include_str!("../bf/Runtime.bf")),
        ("ComptimeInfo.bf", include_str!("../bf/ComptimeInfo.bf")),
        // N35: the four-lane vectors; used only by a program that names one.
        ("Numerics.bf", include_str!("../bf/Numerics.bf")),
        // N35: reference counts; used only by a program that names them.
        ("RefCounted.bf", include_str!("../bf/RefCounted.bf")),
        ("Random.bf", include_str!("../bf/Random.bf")),
        ("ProgramArgs.bf", include_str!("../bf/ProgramArgs.bf")),
        // N39: `Array.Sort(arr, …)`.
        ("Array.bf", include_str!("../bf/Array.bf")),
        ("Split.bf", include_str!("../bf/Split.bf")),
        ("TextEscape.bf", include_str!("../bf/TextEscape.bf")),
        ("HashCode.bf", include_str!("../bf/HashCode.bf")),
        ("ConsoleColor.bf", include_str!("../bf/ConsoleColor.bf")),
        ("ParseAs.bf", include_str!("../bf/ParseAs.bf")),
        ("ICollection.bf", include_str!("../bf/ICollection.bf")),
        ("CharText.bf", include_str!("../bf/CharText.bf")),
        ("Version.bf", include_str!("../bf/Version.bf")),
        ("BitConverter.bf", include_str!("../bf/BitConverter.bf")),
        ("ArrayMore.bf", include_str!("../bf/ArrayMore.bf")),
        ("BumpAllocator.bf", include_str!("../bf/BumpAllocator.bf")),
        ("Diagnostics.bf", include_str!("../bf/Diagnostics.bf")),
        // N41: System.Threading.
        ("Threading.bf", include_str!("../bf/Threading.bf")),
        ("Interlocked.bf", include_str!("../bf/Interlocked.bf")),
        // N46.
        ("Tasks.bf", include_str!("../bf/Tasks.bf")),
        ("StreamMore.bf", include_str!("../bf/StreamMore.bf")),
        ("LittleEndian.bf", include_str!("../bf/LittleEndian.bf")),
        ("Cryptography.bf", include_str!("../bf/Cryptography.bf")),
        ("Comparison.bf", include_str!("../bf/Comparison.bf")),
        ("LinkedList.bf", include_str!("../bf/LinkedList.bf")),
        ("BinaryHeap.bf", include_str!("../bf/BinaryHeap.bf")),
        ("Process.bf", include_str!("../bf/Process.bf")),
        ("Socket.bf", include_str!("../bf/Socket.bf")),
        // N47: what upstream's own libraries and tools ask for.
        ("Encoding.bf", include_str!("../bf/Encoding.bf")),
        ("Utf8.bf", include_str!("../bf/Utf8.bf")),
        ("StringRefer.bf", include_str!("../bf/StringRefer.bf")),
        ("ErrorHandlers.bf", include_str!("../bf/ErrorHandlers.bf")),
        ("FileRest.bf", include_str!("../bf/FileRest.bf")),
        ("GcMore.bf", include_str!("../bf/GcMore.bf")),
        ("Platform.bf", include_str!("../bf/Platform.bf")),
    ]
}

/// (A file that another one of these uses must have that one's words too: the
/// test `library_words.rs` compiles a program for each word by itself.)
/// N38: the prelude files that no other one needs, with the words one of
/// which a program that uses them must contain. A program without any is
/// compiled without the file.
pub fn left_out_unless(file: &str) -> Option<&'static [&'static str]> {
    Some(match file {
        "Numerics.bf" => &["float4", "int32_4", "bool4"],
        "RefCounted.bf" => &["RefCounted"],
        "ScopeCStr.bf" => &["ToScopeCStr"],
        "FormatObjects.bf" => &["params"],
        // (N46: what only a hook of these two interfaces is given.)
        "MethodApply.bf" => &["IComptimeMethodApply", "IOnFieldInit"],
        "FormatMore.bf" | "CharText.bf" => &[],
        "FormatOwn.bf" => &["IFormattable", ":Q}", "DateTime", "CultureInfo"],
        "Culture.bf" => &["CultureInfo"],
        "Delegate.bf" => &["event", "Event<", "GetFuncPtr", "GetTarget"],
        "TypeInstance.bf" => &["TypeInstance"],
        "DelegateMore.bf" => &["event", "Event<", "GetFuncPtr", "GetTarget"],
        "Equatable.bf" => &["IEquatable"],
        "Random.bf" => &["Random", "gRand"],
        "Diagnostics.bf" => &["Path.Equals", "CompareKind", "Debug", "Stopwatch", ".Elapsed.", ".Elapsed)", ".Elapsed;", ".Elapsed,", ".Elapsed ", ".Elapsed}"],
        "Threading.bf" => &["Thread", "Monitor", "WaitEvent", "Lazy", "Task", "CancellationToken", "Process", "Platform."],
        "Interlocked.bf" => &["Interlocked", "Volatile"],
        "IO.bf" => &[
            "Console.In", "File", "Directory", "Stream", "Path", "Environment", "Encoding", "UTF16", ".UTF8", "WriteAllLines", "HasExtension", "IsDirectorySeparatorChar", "MD5", "SHA256", "HashEncode", "CompareKind", "WildcareCompare", "EnumerateFlags", "GetActualPathName",
            "Process", "Substream", "GetLastWriteTime", "OSVersion", "OperatingSystem", "PlatformID",
            "Platform.",
        ],
        "FileMore.bf" => &["Path.Equals", "CompareKind",
            "File.ReadAll(", "File.WriteAll(", "WriteAllLines", "File.Move", "File.Copy", "Directory.Move", "StreamReader", "GetRelativePath",
            "GetTempFileName", "HasExtension", "IsDirectorySeparatorChar",
        ],
        "FileTime.bf" => &["GetLastWriteTime"],
        "Tasks.bf" => &["ThreadPool", "Task", "CancellationToken"],
        "StreamMore.bf" => &["NullStream", "Substream", "DynMemStream", "BufferedStream"],
        "LittleEndian.bf" => &["LittleEndian", "MD5", "SHA256", "HashEncode"],
        "Cryptography.bf" => &["MD5", "SHA256", "HashEncode"],
        "Comparison.bf" => &["Comparison", "BinaryHeap"],
        "LinkedList.bf" => &["LinkedList"],
        "BinaryHeap.bf" => &["BinaryHeap"],
        "TypeCode.bf" => &["TypeCode"],
        "CompilerMore.bf" => &["Compiler.Is", "Compiler.Assert"],
        "Process.bf" => &["Process", "Platform."],
        "Socket.bf" => &["Socket"],
        "Utf8.bf" => &["UTF8.", "GetChar32", "Encoding", "IsCombiningMark", "UTF16", ".UTF8"],
        "Encoding.bf" => &["Encoding", "UTF16", ".UTF8"],
        "StringRefer.bf" => &["NullTerminate", "CreateFlags", "PrepareBuffer", "StackSplit", "MoveTo(", "Reference(", "AdjustPtr", "NewOrSet", "String.Empty", "Encoding", "UTF16", ".UTF8"],
        "ErrorHandlers.bf" => &["ErrorHandler", "AssertError", "ErrorStage"],
        "TextRest.bf" => &["HasMultibyteChars", "LastIndexOf(", "String.Compare("],
        "PathMore.bf" => &[
            "Path.Equals", "CompareKind", "GetActualPathName", "WildcareCompare", "IsFileSystemCaseSensitive", "MaxPath", "EnumerateFlags", "Directory.Enumerate",
        ],
        "FileRest.bf" => &["FileAttributes", "UnbufferedFileStream", "SetCurrentDirectory", "File.SetAttributes", "File.GetAttributes"],
        "GcMore.bf" => &["GC.", "GCMarkMembers"],
        "Platform.bf" => &["Platform."],
        "MemoryStream.bf" => &["MemoryStream"],
        "StringStream.bf" => &["StringStream"],
        "ConsoleIn.bf" => &["Console.In"],
        "OperatingSystem.bf" => &["OSVersion", "OperatingSystem", "PlatformID"],
        "Guid.bf" => &["Guid"],
        "Lazy.bf" => &["Lazy"],
        "RuntimeMore.bf" => &["NotImplemented"],
        "TimeSpan.bf" => &[
            "TimeSpan", "DateTime", "DayOfWeek", "GetLastWriteTime", ".Elapsed.", ".Elapsed)", ".Elapsed;", ".Elapsed,", ".Elapsed ", ".Elapsed}",
        ],
        "StopwatchSpan.bf" => &[".Elapsed.", ".Elapsed)", ".Elapsed;", ".Elapsed,", ".Elapsed ", ".Elapsed}"],
        "DateTime.bf" => &["DateTime", "DayOfWeek", "GetLastWriteTime"],
        "EnvironmentMore.bf" => &["EnvironmentVariable", "Environment.Exit", "Process", "Platform."],
        "ProgramArgs.bf" => &["String[]"],
        "BumpAllocator.bf" => &["BumpAllocator", "ListWithAlloc", "StringWithAlloc"],
        "Reflect.bf" => &[
            "GetMethods", "GetFields", "GetField(\"", "GetMethod(\"", "CustomAttribute<", "CustomAttributes<", "Variant", "BaseType", "IsSubtypeOf", "ImplementsInterface", "CreateObject", "GetFullName", "GetGenericArg",
            "IsGenericType", "GenericParamCount", "SplitList", "UnderlyingType", "TypeIdEnd", ".TypeId", "GetParamName", ".FieldCount",
        ],
        "CustomAttributes.bf" => &["CustomAttributes<"],
        "ComptimeInfo.bf" => &["SplitList", "GetField", "GetMethod", "ComptimeFieldInfo", "ComptimeMethodInfo", "MethodError"],
        "Array.bf" => &["Array."],
        // (IO.bf and EnumNames.bf use it.)
        "Split.bf" => &[
            "CompareKind", "WildcareCompare", "EnumerateFlags",
            "Split", "Enum.Parse", "Guid", "Console.In", "File", "Directory", "Stream", "Path", "Environment", "Encoding", "UTF16", ".UTF8", "WriteAllLines", "HasExtension",
            "IsDirectorySeparatorChar", "MD5", "SHA256", "HashEncode", "Process", "Substream", "GetLastWriteTime", "OSVersion", "OperatingSystem", "PlatformID", "Platform.",
        ],
        "ArrayMore.bf" => &[".CopyTo(", ".IndexOf", ".Contains", ".SetAll(", ".CArray("],
        "Pool.bf" | "Handle.bf" => &["Pool", "Handle"],
        "HashSet.bf" => &["HashSet"],
        "IDisposable.bf" => &["IDisposable", "Monitor", "Thread", "WaitEvent", "Lazy", "Task", "CancellationToken", "Process", "Platform."],
        "Queue.bf" => &["Queue"],
        "TextEscape.bf" => &["Escape(", "Unescape("],
        "Version.bf" => &["Version", "OperatingSystem", "PlatformID"],
        "ICollection.bf" => &["ICollection"],
        "ParseAs.bf" => &["IParseable", "Guid"],
        "HashCode.bf" => &["HashCode."],
        "ConsoleColor.bf" => &["ConsoleColor", "ForegroundColor", "BackgroundColor", "ResetColor", "Console.Clear"],
        "BitConverter.bf" => &["BitConverter"],
        "SplitList.bf" => &["SplitList"],
        "Probe.bf" => &["Probe"],
        "Option.bf" => &["Option"],
        "TextMore.bf" => &["Path.Equals", "CompareKind", "CopyTo", "Slice(",
            "PadLeft", "PadRight", ".Join(", "IsWhiteSpace", "IsNullOrWhiteSpace", ".Concat(", "IndexOfAny", "DecodedChars", "Encoding", "UTF16", ".UTF8", "Quote",
            "UTF8Enumerator", "char32", "RemoveFrom", "RemoveToEnd", ".Adjust(", "EndPtr", ".IsNull",
            "TrueString", "FalseString", "IFormattable", ":Q}", "DateTime", "CultureInfo",
        ],
        "StringBytes.bf" => &["Span", "uint8", "ToRawData"],
        "TrimChar.bf" => &["Trim(", "TrimStart(", "TrimEnd("],
        "ListMore.bf" => &[
            "DynMemStream", "NullStream", "Substream", "BufferedStream", "Capacity", "AddFront", "Reversed", "FindIndex", "LastIndexOf", "RemoveAll", "GetAndRemove", "GetRange", "Resize", "CopyTo",
            "SetAll", "BinarySearch", "ClearAndDeleteItems", "GrowUnin", "GrowUnit", ".Insert(", "RemoveRangeFast", ".Set(", ".Remove()", ".RemoveFast()",
        ],
        "ListFrom.bf" => &[".Split(", ".Keys", ".Values", "Enumerator"],
        "DictionaryMore.bf" => &["GetValue", "ContainsValue", "GetAndRemove", "TryGet(", "TryGetRef("],
        "DictionaryAlt.bf" => &["KeyAlt", "ValueAlt", "GetAlt", "RefAlt", "RemoveAlt", "TryAdd"],
        "EnumNames.bf" => &["Enum.Parse"],
        "MathMore.bf" => &[
            "Barycentric", "CatmullRom", "Hermite", "PI_", "E_d", "E_f", "Acos", "Asin", "Atan", "Cosh", "Sinh", "Tanh", "Cbrt", "Log10", "Truncate", "ToDegrees",
            "ToRadians", "Math.Distance", "Lerp", "SmoothStep", "DivRem", "Math.Align", "WithinEpsilon",
        ],
        _ => return None,
    })
}

/// N43: whether a program has a character of more than one byte (CharText.bf).
pub fn has_wide_char(src: &str) -> bool {
    ["char32", "char16", "'\\u"].iter().any(|w| src.contains(w)) || src.as_bytes().windows(2).any(|w| w[0] == b'\'' && w[1] >= 0x80)
}

/// N43: whether a program has a format that FormatMore.bf is for: in a hole,
/// `{x:+0;-0}`, or as a text of its own, `n.ToString(s, "0.0%", null)`.
pub fn has_rare_format(src: &str) -> bool {
    let rare = |spec: &str| {
        let mut c = spec.chars();
        let first = c.next().unwrap_or('0');
        let rest = c.as_str();
        match first.is_ascii_alphabetic() && rest.chars().all(|c| c.is_ascii_digit()) {
            true => matches!(first, 'C' | 'c') || matches!(first, 'G' | 'g') && !rest.is_empty(),
            false => spec.contains(['0', '#']) && !spec.chars().all(|c| matches!(c, '0' | '#' | '.' | ','))
                || spec.contains([',']) && spec.trim_end_matches(',').ends_with(['0', '#']) && spec.ends_with(','),
        }
    };
    let hole = |at: usize| {
        let rest = &src[at + 1..];
        let end = rest.find(['}', '\n']).unwrap_or(0);
        rare(&rest[..end]) && {
            let line = &src[src[..at].rfind('\n').map_or(0, |n| n + 1)..at];
            line.rfind('{').is_some_and(|o| !line[o..].contains('}')) && line.contains('"')
        }
    };
    src.match_indices(':').any(|(at, _)| hole(at))
        || src.split('"').skip(1).any(|t| {
            t.contains(['0', '#']) && t.len() < 40 && t.chars().all(|c| matches!(c, '0' | '#' | '.' | ',' | ';' | '%' | '+' | '-' | '(' | ')' | 'E' | 'e' | ' ')) && rare(t)
                || matches!(t.as_bytes(), [b'G' | b'g', b'0'..=b'9', ..] if rare(t)) && t.len() < 4
        })
}

/// N42: libraries that a program names by their namespace; they are compiled
/// as files of the program.
pub const LIBRARIES: &[(&str, &str, &str)] = &[("System.Linq", "Linq.bf", include_str!("../bf/Linq.bf"))];

static ADDED: std::sync::Mutex<Vec<(&str, &str, &str)>> = std::sync::Mutex::new(Vec::new());

/// A library of a driver's own, as [`LIBRARIES`]: a program that says `using
/// namespace;` has the file `name` with the text `src` among its own. A driver
/// adds it before anything is compiled: a language server reads the libraries
/// once. One whose namespace is there already is not added again.
pub fn add_library(namespace: &'static str, name: &'static str, src: &'static str) {
    let mut added = ADDED.lock().unwrap_or_else(|e| e.into_inner());
    if !LIBRARIES.iter().chain(added.iter()).any(|(ns, ..)| *ns == namespace) {
        added.push((namespace, name, src));
    }
}

/// [`LIBRARIES`], and those that a driver added: (namespace, file, text).
pub fn libraries() -> Vec<(&'static str, &'static str, &'static str)> {
    let added = ADDED.lock().unwrap_or_else(|e| e.into_inner());
    LIBRARIES.iter().chain(added.iter()).copied().collect()
}

/// Methods of our `List` that upstream's has not.
pub const LIST_OWN: &[&str] = &["First", "Last", "Reverse", "Map", "Filter", "Fold"];

/// N43: files of the prelude that count as the program's own for the list
/// below: what they name is there where they are.
pub const NAMING: &[&str] = &["DictionaryAlt.bf", "FileMore.bf", "FileTime.bf", "ParseAs.bf", "StringStream.bf", "ConsoleIn.bf", "OperatingSystem.bf", "Guid.bf", "Lazy.bf", "StreamMore.bf", "Cryptography.bf", "LinkedList.bf", "BinaryHeap.bf", "Process.bf", "Utf8.bf", "Encoding.bf", "DelegateMore.bf", "StringRefer.bf", "ErrorHandlers.bf", "FileRest.bf", "PathMore.bf", "TextRest.bf", "Platform.bf"];

/// N38: methods of the prelude that neither it nor the compiler calls. A
/// program whose text has none of these names is compiled without them: most
/// programs use few, and lowering them all is a good part of a small compile.
/// The test below holds the list to that.
pub const UNUSED_METHODS: &[&str] = &[
    "AddRange", "Answer", "CStr", "ChangeExtension", "Clamp", "Collect", "CompareTo", "ContainsKey",
    "CreateDirectory", "Enumerate", "Exists", "Filter", "First", "Fold", "GetAllocSize", "GetArgCount",
    "GetCustomAttributeCount", "GetDirectories", "GetDirectoryPath", "GetExecutableFilePath", "GetExtension",
    "GetFileName", "GetFileNameWithoutExtension", "GetFiles", "GetFullPath", "GetMethodCount", "GetOffset",
    "GetParamCount", "GetProcessId", "GetSize", "GetStrArg", "GetSymbol", "GetTempPath",
    "GetTimestamp", "GetTotalAllocSize", "GetTypeId", "GetValueOrDefault", "IgnoreError", "IsControl", "IsFinite", "IsInfinity",
    "IsLetterOrDigit", "IsLower", "IsNaN", "IsNegative", "IsNegativeInfinity", "IsNullOrEmpty", "IsNumber", "IsPositiveInfinity", "IsSubnormal", "IsUpper",
    "Last", "Load", "Map", "MoveMask", "Parse", "PopBack", "PopFront", "RSqrt", "ReadLine",
    "ReadToEnd", "RemoveAtFast", "RemoveFast", "RemoveFromEnd", "RemoveFromStart", "RemoveRange", "Reset", "Restart", "Reverse", "Select", "Sign",
    "Sleep", "Slice", "Sort", "Split", "StartNew", "Stop", "Store", "StrEq", "ToArray", "ToRawData", "Trim",
];

#[cfg(test)]
mod tests {
    /// A name of [`UNUSED_METHODS`] may stand in the corlib only where a public
    /// method of that name is declared (no virtual one, no interface's), and in
    /// no string of the compiler.
    #[test]
    fn unused_methods_are_unused() {
        fn read(dir: &std::path::Path, ext: &str, out: &mut Vec<(String, String)>) {
            for e in std::fs::read_dir(dir).unwrap() {
                let p = e.unwrap().path();
                // (The language server lowers nothing: a name in it, or in its
                // tests, is no call that the compiler makes.)
                if p.ends_with("newbf-lsp") || p.ends_with("newbf-driver/tests/lsp.rs") {
                    continue;
                }
                if p.is_dir() {
                    read(&p, ext, out);
                } else if p.extension().and_then(|x| x.to_str()) == Some(ext) && !p.ends_with("newbf-corlib/src/lib.rs") {
                    out.push((p.file_name().unwrap().to_string_lossy().into(), std::fs::read_to_string(&p).unwrap()));
                }
            }
        }
        let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let (mut bf, mut rs) = (Vec::new(), Vec::new());
        read(&here.join("bf"), "bf", &mut bf);
        // (A library counts as a file of the program that asks for it.)
        bf.retain(|(file, _)| !super::LIBRARIES.iter().any(|(_, f, _)| f == file) && !super::NAMING.contains(&file.as_str()));
        read(&here.join(".."), "rs", &mut rs);
        let word = |c: char| c.is_alphanumeric() || c == '_';
        let is_word = |text: &str, at: usize, n: usize| {
            !text[..at].ends_with(word) && !text[at + n..].starts_with(word)
        };
        let mut bad = Vec::new();
        for name in super::UNUSED_METHODS {
            let mut declared = 0;
            for (file, text) in &bf {
                for (i, line) in text.lines().enumerate() {
                    let code = line.split("//").next().unwrap_or("");
                    for (at, _) in code.match_indices(name).filter(|(at, _)| is_word(code, *at, name.len())) {
                        let before: Vec<&str> = code[..at].split_whitespace().collect();
                        let decl = before.first() == Some(&"public")
                            && !before.iter().any(|w| matches!(*w, "virtual" | "override" | "abstract" | "extern" | "=>" | "{"))
                            && code[..at].ends_with(' ')
                            && code[at + name.len()..].starts_with(['(', '<']);
                        declared += decl as usize;
                        if !decl {
                            bad.push(format!("{file}:{}: uses `{name}`", i + 1));
                        }
                    }
                }
            }
            if declared == 0 {
                bad.push(format!("no method `{name}` in the corlib"));
            }
            for (file, text) in &rs {
                for (i, line) in text.lines().enumerate() {
                    for part in line.split('"').skip(1).step_by(2).filter(|p| !p.contains(' ')) {
                        if part.match_indices(name).any(|(at, _)| is_word(part, at, name.len())) {
                            bad.push(format!("{file}:{}: names `{name}`", i + 1));
                        }
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    /// N12: every C symbol the corlib links by `[LinkName]` is listed in
    /// docs/GUIDE.md ("C symbols the corlib links"), and every corlib
    /// `extern` carries a `[LinkName]`, so a new outside symbol is a
    /// deliberate change (ROSLIN's static JIT resolves from a fixed table).
    #[test]
    fn corlib_link_names_are_listed() {
        let guide = include_str!("../../../docs/GUIDE.md");
        let a = guide.find("<!-- corlib-linkname-begin -->").expect("GUIDE.md: begin marker");
        let b = guide.find("<!-- corlib-linkname-end -->").expect("GUIDE.md: end marker");
        let listed: Vec<&str> = guide[a..b]
            .lines()
            .filter(|l| l.starts_with("- "))
            .flat_map(|l| l.split(" — ").next().unwrap_or("").split('`').skip(1).step_by(2))
            .collect();
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("bf");
        let mut bad = Vec::new();
        let mut seen = 0;
        for e in std::fs::read_dir(&dir).unwrap() {
            let p = e.unwrap().path();
            if p.extension().and_then(|x| x.to_str()) != Some("bf") {
                continue;
            }
            let text = std::fs::read_to_string(&p).unwrap();
            let file = p.file_name().unwrap().to_string_lossy().to_string();
            let mut prev = "";
            for (n, line) in text.lines().enumerate() {
                let code = line.split("//").next().unwrap_or("");
                let mut rest = code;
                while let Some(i) = rest.find("LinkName(\"") {
                    let r = &rest[i + 10..];
                    let sym = &r[..r.find('"').unwrap_or(r.len())];
                    seen += 1;
                    if !listed.contains(&sym) {
                        bad.push(format!("{file}:{}: [LinkName(\"{sym}\")] is not listed in docs/GUIDE.md", n + 1));
                    }
                    rest = r;
                }
                let words: Vec<&str> = code.split_whitespace().collect();
                if words.contains(&"extern") && !code.contains("LinkName") && !prev.contains("LinkName") {
                    bad.push(format!("{file}:{}: an extern without [LinkName]", n + 1));
                }
                prev = code;
            }
        }
        assert!(seen > 0, "no [LinkName] found under {}", dir.display());
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }
}
