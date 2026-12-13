// expect: 42
// The time of day, and dates as text, with sums and in order (N42).
using System;
using System.IO;
using System.Collections;
class Program {
 static void P(DateTime d, StringView f) { let s = scope String(); d.ToString(s, f); Seen.Line(s); }
 static int Main() {
  let d = DateTime(2024, 2, 29, 13, 4, 5, 78);
  { let t__ = d; Seen.Line(scope $"{t__}"); };
  for (let f in StringView[?]("d","D","f","F","g","G","m","o","r","s","t","T","u","y","yyyy-MM-dd HH:mm:ss.fff","yy ddd MMM h.m.s tt","'day' d \\d FFF", "%d")) P(d, f);
  Seen.Line(scope $"{d.Year} {d.Month} {d.Day} {d.DayOfWeek} {d.DayOfYear} {d.Hour} {d.Minute} {d.Second} {d.Millisecond} {d.TimeOfDay} {d.Kind}");
  { let t__ = d.AddYears(1).Value; Seen.Line(scope $"{t__}"); };
  { let t__ = d.AddMonths(-3).Value; Seen.Line(scope $"{t__}"); };
  { let t__ = d.AddDays(366.5); Seen.Line(scope $"{t__}"); };
  { let t__ = (d + TimeSpan(1,0,0)).Value; Seen.Line(scope $"{t__}"); };
  { let t__ = d - TimeSpan(14,0,0); Seen.Line(scope $"{t__}"); };
  let e = DateTime(1999, 12, 31);
  { let t__ = d - e; Seen.Line(scope $"{t__}"); };
  Seen.Line(scope $"{d > e} {d == e} {d < e} {d != e} {DateTime.IsLeapYear(1900).Value} {DateTime.DaysInMonth(2023, 2).Value}");
  let n = DateTime.UtcNow; { let t__ = n.Year >= 2025 && n.Kind == .Utc; Seen.Line(scope $"{t__}"); };
  let l = DateTime.Now; { let t__ = (l.ToUniversalTime() - n).TotalSeconds < 60 && l.Kind == .Local; Seen.Line(scope $"{t__}"); }; { let t__ = DateTime.Today <= l; Seen.Line(scope $"{t__}"); };
  let u = DateTime.SpecifyKind(d, .Utc); { let t__ = u.ToLocalTime().ToUniversalTime() == u; Seen.Line(scope $"{t__}"); }; { let t__ = u.ToFileTimeUtc().Value; Seen.Line(scope $"{t__}"); }; P(DateTime.FromFileTimeUtc(133000000000000000), "u");
  { let t__ = DateTime.MaxValue; Seen.Line(scope $"{t__}"); }; { let t__ = DateTime.MinValue.AddTicks(-1) case .Err; Seen.Line(scope $"{t__}"); };
  return Seen.Done(
            "2/29/2024 1:04:05 PM\n" +
            "2/29/2024\n" +
            "Thursday, February 29, 2024\n" +
            "Thursday, February 29, 2024 1:04 PM\n" +
            "Thursday, February 29, 2024 1:04:05 PM\n" +
            "2/29/2024 1:04 PM\n" +
            "2/29/2024 1:04:05 PM\n" +
            "February 29\n" +
            "2024-02-29T13:04:05.0780000\n" +
            "Thu, 29 Feb 2024 13:04:05 GMT\n" +
            "2024-02-29T13:04:05\n" +
            "1:04 PM\n" +
            "1:04:05 PM\n" +
            "2024-02-29 13:04:05Z\n" +
            "February 2024\n" +
            "2024-02-29 13:04:05.078\n" +
            "24 Thu Feb 1.4.5 PM\n" +
            "day 29 d 078\n" +
            "29\n" +
            "2024 2 29 Thursday 60 13 4 5 78 13:04:05.0780000 Unspecified\n" +
            "2/28/2025 1:04:05 PM\n" +
            "11/29/2023 1:04:05 PM\n" +
            "3/2/2025 1:04:05 AM\n" +
            "2/29/2024 2:04:05 PM\n" +
            "2/28/2024 11:04:05 PM\n" +
            "8826.13:04:05.0780000\n" +
            "True False False True False 28\n" +
            "True\n" +
            "True\n" +
            "True\n" +
            "True\n" +
            "133536854450780000\n" +
            "2022-06-18 04:26:40Z\n" +
            "12/31/9999 11:59:59 PM\n" +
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
