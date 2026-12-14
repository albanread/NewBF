// expect: 73
// N47: Swap! of two properties that give a place.
using System;
struct Sel { public int a; } 
class Cur { public Sel? mSelection = Sel() { a = 1 }; public Sel mS; public ref Sel Ref => ref mS; }
class Program { public static int32 Main() { let x = scope Cur(); let y = scope Cur(); y.mSelection.ValueRef.a = 7; y.mS.a = 3;
 Swap!(x.mSelection.ValueRef, y.mSelection.ValueRef); Swap!(x.Ref, y.Ref); return (int32)(x.mSelection.Value.a * 10 + x.mS.a); } } // 73
