**Totals: 48/78 files compiled; 107/107 `[Test]` methods passed** (the total counts only files that compiled).

| file | compiled? | passed / total | first diagnostic |
|---|---|---|---|
| Aliases.bf | yes | 2 / 2 |  |
| Anonymous.bf | yes | 1 / 1 |  |
| Append.bf | yes | 0 / 0 |  |
| AppendDebugInfo.bf | no | 0 / 0 | AppendDebugInfo.bf:77: error: 'new:alloc': 'alloc' is not an allocator (its type has no 'AllocObject', 'AllocTyped', 'Alloc' or 'Free' method) (in 'AppendDebugI |
| Arrays.bf | yes | 1 / 1 |  |
| Bitfields.bf | yes | 1 / 1 |  |
| Boxing.bf | no | 0 / 0 | Boxing.bf:75: error: no method 'GetBoxed' matching these arguments on 'saVariant' (in 'Boxing.TestBasics') |
| Cascades.bf | yes | 1 / 1 |  |
| Comptime.bf | no | 0 / 0 | Comptime.bf:572: error: cannot resolve 'typeof(ClassB).GetField("mA").Value.GetValue<int>(null, var': NewBF found no member, method or value for it (in 'Comptim |
| ConstEval.bf | no | 0 / 0 | ConstEval.bf:87: error: cannot iterate over 'numList.Split(',')': NewBF knows no enumerator for its type (in 'ConstEval.GetSorted') |
| ConstExprs.bf | no | 0 / 0 | ConstExprs.bf:144: error: no method 'GetGenericArg' matching these arguments on '(type as SpecializedGenericType)' (in 'ConstExprs.GetConstArg') |
| ConstraintReification.bf | no | 0 / 0 | ConstraintReification.bf:39: error: undefined value reaches code: cmp sge is undef:i64 (in 'ConstraintReification.GetRuntimeType') |
| Constraints.bf | no | 0 / 0 | Constraints.bf:46: error: cannot infer the type arguments of generic method 'Method1' from these arguments; write them explicitly ('Method1<…>(…)') (in 'Constra |
| CrashCatcher.bf | yes | 0 / 0 |  |
| CustomObjectAlloc.bf | yes | 1 / 1 |  |
| Defaults.bf | yes | 1 / 1 |  |
| Delegates.bf | no | 0 / 0 | Delegates.bf:278: error: undefined value reaches code: stored value is undef:ptr (in 'Delegates.TestCasting') |
| EmittedInterfaces.bf | yes | 1 / 1 |  |
| Enums.bf | yes | 4 / 4 |  |
| Expressions.bf | yes | 2 / 2 |  |
| ExtensionMethods.bf | yes | 1 / 1 |  |
| Extensions.bf | no | 0 / 0 | Extensions.bf:383: error: the name 'LibA0' does not exist in the current context (in 'Extensions.TestDictionary') |
| FileHandles.bf | yes | 0 / 0 |  |
| Floats.bf | yes | 16 / 16 |  |
| FuncRefs.bf | yes | 5 / 5 |  |
| Functions.bf | no | 0 / 0 | Functions.bf:441: error: cannot resolve 'func0 = => ClassA.GetB': NewBF found no member, method or value for it (in 'Functions.TestBasics') |
| Generics.bf | no | 0 / 0 | Generics.bf:466: error: the name 'LibA0' does not exist in the current context (in 'Generics.TestBasics') |
| Generics2.bf | no | 0 / 0 | Generics2.bf:78: error: the name 'mComparer' does not exist in the current context (an outside symbol needs an 'extern' with '[LinkName]') (in 'TestFunc$R5S109. |
| Globals.bf | no | 0 / 0 | Globals.bf:124: error: the name 'LibSpace' does not exist in the current context (in 'Globals.TestBasics') |
| Helper.bf | yes | 0 / 0 |  |
| Indexers.bf | yes | 1 / 1 |  |
| Initializers.bf | yes | 1 / 1 |  |
| Interfaces.bf | no | 0 / 0 | Interfaces.bf:136: error: the name 'HitboxValue' does not exist in the current context (in 'Interfaces.IHitbox.get_Hitbox') |
| Interop.bf | no | 0 / 0 | Interop.bf:458: error: no method 'MethodA2' matching these arguments on 'sa0' (in 'Interop.TestBasics') |
| Ints.bf | yes | 10 / 10 |  |
| LambdaCaptureMarking.bf | yes | 4 / 4 |  |
| Lambdas.bf | no | 0 / 0 | Lambdas.bf:169: error: this initializer's object has no type NewBF can resolve here (in 'Lambdas.TestClosuresOfAnotherProjectsTypes') |
| LocalFunctions.bf | yes | 13 / 13 |  |
| Lookups.bf | yes | 0 / 0 |  |
| Loops.bf | yes | 1 / 1 |  |
| MathIntrinsics.bf | yes | 3 / 3 |  |
| MemoryIntrinsics.bf | yes | 1 / 1 |  |
| MethodCalls.bf | no | 0 / 0 | MethodCalls.bf:336: error: the type of a '(.)' cast cannot be inferred here (in 'MethodCalls.TestBasics') |
| MethodSelection.bf | no | 0 / 0 | MethodSelection.bf:135: error: the name 'Handler' does not exist in the current context (in 'MethodSelection.TestBasics') |
| Mixins.bf | no | 0 / 0 | Mixins.bf:178: error: the name 'ExtendSpan' does not exist in the current context (an outside symbol needs an 'extern' with '[LinkName]') (in 'Mixins.TestBasics |
| NullConditional.bf | yes | 3 / 3 |  |
| Nullable.bf | yes | 3 / 3 |  |
| Numerics.bf | no | 0 / 0 | Numerics.bf:18: error: the name 'bool4' does not exist in the current context (in 'Numerics.TestNativeVectors') |
| Objects.bf | yes | 2 / 2 |  |
| Opaques.bf | yes | 1 / 1 |  |
| Operators.bf | no | 0 / 0 | Operators.bf:735: error: this compound assignment has no operator for the property's type (in 'Operators.TestBasics') |
| Params.bf | no | 0 / 0 | Params.bf:20: error: no method 'GetGenericArgType' matching these arguments on 'methodInfo' (in 'Params.StringFormatAttribute.OnMethodInit') |
| Precedence.bf | yes | 1 / 1 |  |
| Program.bf | yes | 0 / 0 |  |
| Properties.bf | yes | 1 / 1 |  |
| Reflection.bf | no | 0 / 0 | Reflection.bf:290: error: no method 'GetType' matching these arguments on 'mDefaultValue' (in 'Reflection.ClassF.__newbf_fapply_35_0') |
| Reflection2.bf | no | 0 / 0 | Reflection2.bf:14: error: undefined value reaches code: cmp ne is undef:i64 (in 'Reflection2.RemovePtr') |
| ReflectionInvoke.bf | no | 0 / 0 | ReflectionInvoke.bf:81: error: no method 'GetMethods' matching these arguments on 'type' (in 'ReflectionInvoke.Method') |
| ScopeStackMark.bf | yes | 1 / 1 |  |
| Scopes.bf | yes | 4 / 4 |  |
| ShortCircuit.bf | yes | 1 / 1 |  |
| SizedArrays.bf | yes | 6 / 6 |  |
| Spaceship.bf | yes | 1 / 1 |  |
| Strings.bf | no | 0 / 0 | Strings.bf:26: error: no method 'ToConstNativeW' matching these arguments on '"Test"' (in 'Strings.TestBasics') |
| StructInit.bf | yes | 0 / 0 |  |
| Structs.bf | no | 0 / 0 | Structs.bf:353: error: cannot infer the type arguments of generic method 'Test' from these arguments; write them explicitly ('Test<…>(…)') (in 'Structs.TestStri |
| Switches.bf | yes | 2 / 2 |  |
| Threads.bf | no | 0 / 0 | Threads.bf:13: error: no method 'Start' matching these arguments on 'thread' (in 'Threads.TestJoinAfterJoined') |
| TrackedAlloc.bf | yes | 0 / 0 |  |
| Tuples.bf | yes | 3 / 3 |  |
| TypeLookup.bf | yes | 0 / 0 |  |
| TypeNames.bf | yes | 2 / 2 |  |
| TypedAllocatorMixins.bf | no | 0 / 0 | TypedAllocatorMixins.bf:45: error: 'new:ScopedAllocTyped!': mixin allocators are not supported yet (in 'TypedAllocatorMixins.AllocateList') |
| Unions.bf | yes | 1 / 1 |  |
| UsingField.bf | yes | 2 / 2 |  |
| UsingStatic.bf | yes | 0 / 0 |  |
| VarArgs.bf | no | 0 / 0 | VarArgs.bf:27: error: no method 'Start' matching these arguments on 'vaArgs' (in 'VarArgsTests.MethodA') |
| Virtuals.bf | yes | 2 / 2 |  |
