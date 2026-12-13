// expect: 42
// A FileStream's place, size and the ways to open it (N42).
using System;
using System.IO;
using System.Collections;
class Program {
 static int Main() {
  let path = scope String(); Path.GetTempPath(path); path.AppendF("nbf_fs_{}.bin", Environment.GetProcessId());
  defer File.Delete(path).IgnoreError();
  { let f = scope FileStream();
  if (f.Create(path) case .Err) return 1;
  for (int32 i < 10) f.Write(i * i);
  Seen.Line(scope $"{f.Length} {f.Position} {f.CanRead} {f.CanWrite}");
  f.Position = 12;
  Seen.Line(scope $"{f.Read<int32>().Value} {f.Position}");
  f.Seek(-4, .FromEnd); { let t__ = f.Read<int32>().Value; Seen.Line(scope $"{t__}"); };
  f.Seek(8); f.Write<int32>(77);
  f.Seek(-4, .Relative); { let t__ = f.Peek<int32>().Value; Seen.Line(scope $"{t__}"); };
  f.SetLength(20); Seen.Line(scope $"{f.Length}");
  f.Position = 0; int32 sum = 0; while (f.Read<int32>() case .Ok(let v)) sum += v; { let t__ = sum; Seen.Line(scope $"{t__}"); };
  f.Position = 18; f.Align(8); Seen.Line(scope $"{f.Length} {f.Position}"); }
  let g = scope FileStream();
  { let t__ = g.Open(path, .CreateNew, .Write) case .Err; Seen.Line(scope $"{t__}"); };
  { let t__ = g.Open(path, .Read) case .Ok; Seen.Line(scope $"{t__}"); };
  Seen.Line(scope $"{g.CanRead} {g.CanWrite} {g.Length} {g.Write<int32>(3) case .Err}");
  { let t__ = g.Open(path, .Append, .Write) case .Ok; Seen.Line(scope $"{t__}"); }; g.Write((uint8)5); { let t__ = g.Length; Seen.Line(scope $"{t__}"); };
  { let t__ = g.Open(path, .Truncate, .ReadWrite) case .Ok; Seen.Line(scope $"{t__}"); }; { let t__ = g.Length; Seen.Line(scope $"{t__}"); }; g.Close();
  { let t__ = g.Open("/nowhere/x") case .Err(.NotFound); Seen.Line(scope $"{t__}"); };
  { let t__ = g.Open("/tmp") case .Err; Seen.Line(scope $"{t__}"); };
  return Seen.Done(
            "40 40 True True\n" +
            "9 16\n" +
            "81\n" +
            "77\n" +
            "20\n" +
            "103\n" +
            "24 24\n" +
            "True\n" +
            "True\n" +
            "True False 24 True\n" +
            "True\n" +
            "25\n" +
            "True\n" +
            "0\n" +
            "True\n" +
            "True\n"); } }

/// Keeps the lines written, and at the end compares them with what they should be.
static class Seen {
    static String sText = new String() ~ delete _;
    public static void Line(StringView s) { sText.Append(s); sText.Append('\n'); }
    public static void Line() { sText.Append('\n'); }
    public static void Add(StringView s) { sText.Append(s); }
    public static void Line(int n) { sText.AppendF("{}\n", n); }
    public static int Done(StringView want) {
        if (sText == want) return 42;
        Console.WriteLine("got:");
        Console.WriteLine(sText);
        return 1;
    }
}
