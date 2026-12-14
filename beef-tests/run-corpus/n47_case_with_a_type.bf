// expect: 5
// N47: 'case .Ok(int len)' declares len.
using System;
class Program { static Result<int> F() => .Ok(5); public static int32 Main() { if (F() case .Ok(int len)) return (int32)len; return 1; } }
