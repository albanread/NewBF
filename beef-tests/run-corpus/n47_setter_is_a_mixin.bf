// expect: 4
// N47: 'set => Mixin!(...)' and 'void F() => Mixin!(...)'.
using System;
class W { String mT ~ delete _; public StringView T { get => mT; set => String.NewOrSet!(mT, value); } }
class Program { public static int32 Main() { let w = scope W(); w.T = "ab"; w.T = "abcd"; return (int32)w.T.Length; } } // 4
