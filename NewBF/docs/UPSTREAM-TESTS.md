# NewBF against upstream Beef's own language tests

Generated 2026-12-11 at commit 2445fc5 (N10; the table is committed in the next commit) by
`cargo run -p newbf-tests --bin upstream_tests -- $NEWBF_UPSTREAM docs/UPSTREAM-TESTS.md`,
where `NEWBF_UPSTREAM` is upstream's `IDEHelper/Tests/src` (78 files of `[Test]`
methods; they are read from the upstream checkout and never copied here).

Each file is compiled alone with NewBF's corlib and a minimal `Test` shim
(`Assert`/`FatalError` count failures), and each static parameterless `[Test]`
method runs under the JIT in a child process. "first diagnostic" is the first
error that stopped the compile, or the tests that crashed or hung.

**Totals: 7/78 files compiled; 3/3 `[Test]` methods passed** (the total counts only files that compiled).

| file | compiled? | passed / total | first diagnostic |
|---|---|---|---|
| Aliases.bf | no | 0 / 0 | Aliases.bf:95: parse error: expected an expression |
| Anonymous.bf | no | 0 / 0 | Anonymous.bf:14: error: cannot assign to 'retVals.mA': not a storable place (in 'Anonymous.StructA.GetVals') |
| Append.bf | no | 0 / 0 | Append.bf:92: error: the name 'Self' does not exist in the current context (in 'Append.ClassG.get_sValue') |
| AppendDebugInfo.bf | no | 0 / 0 | AppendDebugInfo.bf:22: error: the name 'GuardSize' does not exist in the current context (in 'AppendDebugInfo.GuardAlloc.Alloc') |
| Arrays.bf | no | 0 / 0 | Arrays.bf:27: error: the type of a '(.)' cast cannot be inferred here (in 'Arrays.TestPacking') |
| Bitfields.bf | no | 0 / 0 | Bitfields.bf:33: error: cannot assign to 'sa.A': not a storable place (in 'Bitfields.TestBasics') |
| Boxing.bf | no | 0 / 0 | Boxing.bf:75: error: no method 'GetBoxed' matching these arguments on 'saVariant' (in 'Boxing.TestBasics') |
| Cascades.bf | no | 0 / 0 | Cascades.bf:53: error: the name 'b' does not exist in the current context (in 'Cascades.TestBasics') |
| Comptime.bf | no | 0 / 0 | Comptime.bf:48: error: no method 'EmitTypeBody' matching these arguments on 'Compiler' (in 'Comptime.IFaceAAttribute.ApplyToType') |
| ConstEval.bf | no | 0 / 0 | ConstEval.bf:183: error: the name 'cStrB' does not exist in the current context (in 'ConstEval.TestBasics') |
| ConstExprs.bf | no | 0 / 0 | ConstExprs.bf:107: error: no method 'GetVal' matching these arguments on 'cb' (in 'ConstExprs.TestBasics') |
| ConstraintReification.bf | no | 0 / 0 | ConstraintReification.bf:41: error: the type of a '(.)' cast cannot be inferred here (in 'ConstraintReification.GetRuntimeType') |
| Constraints.bf | no | 0 / 0 | Constraints.bf:167: error: no method 'Get' matching these arguments on 'node' (in 'Constraints.TestCRTPChain') |
| CrashCatcher.bf | yes | 0 / 0 |  |
| CustomObjectAlloc.bf | no | 0 / 0 | CustomObjectAlloc.bf:23: error: the name 'GuardSize' does not exist in the current context (in 'CustomObjectAlloc.ObjAllocator.AllocObject') |
| Defaults.bf | no | 0 / 0 | Defaults.bf:22: error: undefined value reaches code: stored value is undef:i64 (in 'Defaults.StructA.operator StructA$p') |
| Delegates.bf | no | 0 / 0 | Delegates.bf:181: error: no method 'Dispose' matching these arguments on 'e' (in 'Delegates.TestBasics') |
| EmittedInterfaces.bf | no | 0 / 0 | EmittedInterfaces.bf:17: error: no method 'EmitAddInterface' matching these arguments on 'Compiler' (in 'EmittedInterfaces.WidgetAttribute.ApplyToType') |
| Enums.bf | no | 0 / 0 | Enums.bf:54: error: the type of a '(.)' cast cannot be inferred here (in 'Enums.EnumG.Set') |
| Expressions.bf | no | 0 / 0 | Expressions.bf:15: error: the name '{ |
| ExtensionMethods.bf | no | 0 / 0 | ExtensionMethods.bf:23: error: cannot assign to '(&@this).mA': not a storable place (in 'ExtensionMethods.AddTo2') |
| Extensions.bf | no | 0 / 0 | Extensions.bf:336: error: no method 'ToRawData' matching these arguments on 'intSpan' (in 'Extensions.TestBasics') |
| FileHandles.bf | yes | 0 / 0 |  |
| Floats.bf | no | 0 / 0 | Floats.bf:117: error: no method 'ToString' matching these arguments on 'value' (in 'Floats.RoundTripTest') |
| FuncRefs.bf | no | 0 / 0 | FuncRefs.bf:100: error: no method 'Add' matching these arguments on 'mEvt' (in 'FuncRefs.TestA.set_Vec') |
| Functions.bf | no | 0 / 0 | Functions.bf:46: error: cannot infer the type arguments of generic method 'CallBound' from these arguments; write them explicitly ('CallBound<…>(…)') (in 'Funct |
| Generics.bf | no | 0 / 0 | Generics.bf:129: error: cannot infer the type arguments of generic method 'CallGenericDelegate' from these arguments; write them explicitly ('CallGenericDelegat |
| Generics2.bf | no | 0 / 0 | Generics2.bf:193: error: cannot assign to 'a.test': not a storable place (in 'Generics2.GenClassMethodB') |
| Globals.bf | no | 0 / 0 | Globals.bf:19: error: no method 'EmitTypeBody' matching these arguments on 'Compiler' (in '{.Generate') |
| Helper.bf | yes | 0 / 0 |  |
| Indexers.bf | no | 0 / 0 | Indexers.bf:155: error: cannot assign to 'sa[3, 4, 5]': not a storable place (in 'Indexers.TestBasics') |
| Initializers.bf | yes | 1 / 1 |  |
| Interfaces.bf | no | 0 / 0 | Interfaces.bf:136: error: the name 'HitboxValue' does not exist in the current context (in 'Interfaces.IHitbox.get_Hitbox') |
| Interop.bf | no | 0 / 0 | Interop.bf:458: error: no method 'MethodA2' matching these arguments on 'sa0' (in 'Interop.TestBasics') |
| Ints.bf | no | 0 / 0 | Ints.bf:74: error: no method 'Parse' matching these arguments on 'int64' (in 'Ints.Int64ParseTest') |
| LambdaCaptureMarking.bf | no | 0 / 0 | LambdaCaptureMarking.bf:60: error: cannot infer the type arguments of generic method 'Wrap' from these arguments; write them explicitly ('Wrap<…>(…)') (in 'Lamb |
| Lambdas.bf | no | 0 / 0 | Lambdas.bf:157: parse error: expected an expression |
| LocalFunctions.bf | no | 0 / 0 | LocalFunctions.bf:367: error: the name 'LocalA' does not exist in the current context (in 'LocalFunctions.TestL') |
| Lookups.bf | no | 0 / 0 | Lookups.bf:16: error: the name 'global' does not exist in the current context (in '{.Main') |
| Loops.bf | no | 0 / 0 | Loops.bf:96: error: operator '..<' is not supported on these operands (in 'Loops.TestBasics') |
| MathIntrinsics.bf | no | 0 / 0 | MathIntrinsics.bf:9: error: no method 'Sqrt' matching these arguments on 'Math' (in 'MathIntrinsics.SqrtFloat') |
| MemoryIntrinsics.bf | no | 0 / 0 | MemoryIntrinsics.bf:8: error: no method 'MemCmp' matching these arguments on 'Internal' (in 'MemoryIntrinsics.Compare') |
| MethodCalls.bf | no | 0 / 0 | MethodCalls.bf:154: error: cannot assign to 'scPtr.mData[0]': not a storable place (in 'MethodCalls.ModifyC') |
| MethodSelection.bf | no | 0 / 0 | MethodSelection.bf:135: error: the name 'LibA' does not exist in the current context (in 'MethodSelection.TestBasics') |
| Mixins.bf | no | 0 / 0 | Mixins.bf:182: error: no method 'MixA' matching these arguments on 'mc' (in 'Mixins.TestBasics') |
| NullConditional.bf | no | 0 / 0 | NullConditional.bf:82: error: the name 'i' does not exist in the current context (in 'NullConditional.TestBasic') |
| Nullable.bf | no | 0 / 0 | Nullable.bf:58: error: no method 'TryGetValue' matching these arguments on 'intn' (in 'Nullable.TestPrimitives') |
| Numerics.bf | no | 0 / 0 | Numerics.bf:18: error: the name 'bool4' does not exist in the current context (in 'Numerics.TestNativeVectors') |
| Objects.bf | no | 0 / 0 | Objects.bf:38: error: undefined value reaches code: stored value is undef:ptr (in 'Objects.TestBasics') |
| Opaques.bf | no | 0 / 0 | Opaques.bf:30: error: no method 'Modify' matching these arguments on 'sb' (in 'Opaques.TestBasics') |
| Operators.bf | no | 0 / 0 | Operators.bf:60: error: the name 'ZERO_FLAG_BYTE_POSITION' does not exist in the current context (in 'Operators.FlagsRegister.operator uint8') |
| Params.bf | no | 0 / 0 | Params.bf:20: error: no method 'GetGenericArgType' matching these arguments on 'methodInfo' (in 'Params.StringFormatAttribute.OnMethodInit') |
| Precedence.bf | yes | 1 / 1 |  |
| Program.bf | yes | 0 / 0 |  |
| Properties.bf | no | 0 / 0 | Properties.bf:26: error: the name 'sAutoProp' does not exist in the current context (in 'Properties.StructA.IncAutoProp') |
| Reflection.bf | no | 0 / 0 | Reflection.bf:270: error: no method 'GetType' matching these arguments on 'mDefaultValue' (in 'Reflection.OptionAttribute.OnFieldInit') |
| Reflection2.bf | no | 0 / 0 | Reflection2.bf:14: error: undefined value reaches code: cmp ne is undef:i64 (in 'Reflection2.RemovePtr') |
| ReflectionInvoke.bf | no | 0 / 0 | ReflectionInvoke.bf:81: error: no method 'GetMethods' matching these arguments on 'type' (in 'ReflectionInvoke.Method') |
| ScopeStackMark.bf | no | 0 / 0 | ScopeStackMark.bf:17: error: the name 'GC' does not exist in the current context (in 'ScopeStackMark.Item.$dtor') |
| Scopes.bf | no | 0 / 0 | Scopes.bf:57: error: undefined value reaches code: stored value is undef:%s36 (in 'Scopes.$finit') |
| ShortCircuit.bf | no | 0 / 0 | ShortCircuit.bf:34: error: the name 'cOff' does not exist in the current context (in 'ShortCircuit.TestConstFalseAndCase') |
| SizedArrays.bf | no | 0 / 0 | SizedArrays.bf:36: error: cannot assign to 'val0[1]': not a storable place (in 'SizedArrays.TestBasics') |
| Spaceship.bf | yes | 1 / 1 |  |
| Strings.bf | no | 0 / 0 | Strings.bf:26: error: no method 'ToConstNativeW' matching these arguments on '"Test"' (in 'Strings.TestBasics') |
| StructInit.bf | no | 0 / 0 | StructInit.bf:54: error: cannot assign to 'mE0[0]': not a storable place (in 'StructInit.StructE.$ctor0') |
| Structs.bf | no | 0 / 0 | Structs.bf:154: error: cannot assign to 'so.mA': not a storable place (in 'Structs.GetStructN') |
| Switches.bf | no | 0 / 0 | Switches.bf:200: error: the name 'fallthrough' does not exist in the current context (in 'Switches.NestedBreakAssign') |
| Threads.bf | no | 0 / 0 | Threads.bf:13: error: no method 'Start' matching these arguments on 'thread' (in 'Threads.TestJoinAfterJoined') |
| TrackedAlloc.bf | no | 0 / 0 | TrackedAlloc.bf:13: error: no method 'MemSet' matching these arguments on 'Internal' (in 'TrackedAlloc.Alloc') |
| Tuples.bf | no | 0 / 0 | Tuples.bf:93: parse error: expected ':' in conditional expression |
| TypeLookup.bf | no | 0 / 0 | TypeLookup.bf:28: error: cannot assign to 'cc.mClassB_C': not a storable place (in 'TypeLookup.ClassA.Hey') |
| TypeNames.bf | no | 0 / 0 | TypeNames.bf:32: error: no method 'GetFullName' matching these arguments on 'typeof' (in 'TypeNames.TestNames') |
| TypedAllocatorMixins.bf | no | 0 / 0 | TypedAllocatorMixins.bf:45: error: undefined value reaches code: stored value is undef:ptr (in 'TypedAllocatorMixins.AllocateList') |
| Unions.bf | no | 0 / 0 | Unions.bf:59: error: cannot assign to '*((float*)&ub.mInt32)': not a storable place (in 'Unions.TestBasics') |
| UsingField.bf | no | 0 / 0 | UsingField.bf:58: error: the name 'mX' does not exist in the current context (in 'UsingField.Vector2.$ctor2') |
| UsingStatic.bf | no | 0 / 0 | UsingStatic.bf:40: error: the name 'sVal0' does not exist in the current context (in 'UsingStatic.TestBasics') |
| VarArgs.bf | no | 0 / 0 | VarArgs.bf:27: error: no method 'Start' matching these arguments on 'vaArgs' (in 'VarArgsTests.MethodA') |
| Virtuals.bf | no | 0 / 0 | Virtuals.bf:72: error: cannot assign to 'base.Val': not a storable place (in 'Virtuals.PropMid.set_Val') |
