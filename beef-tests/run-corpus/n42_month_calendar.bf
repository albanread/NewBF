// expect: 42
// N42: the pages of a calendar, from DateTime.
using System;
using System.Collections;

namespace Calendar
{
    struct Holiday : this(int month, int day, StringView name)
    {
    }

    class MonthPage
    {
        readonly int mYear;
        readonly int mMonth;
        append List<Holiday> mHolidays;

        public this(int year, int month)
        {
            mYear = year;
            mMonth = month;
        }

        public DateTime First => .(mYear, mMonth, 1);

        public int Days
        {
            get
            {
                return DateTime.DaysInMonth(mYear, mMonth);
            }
        }

        public void Mark(params Span<Holiday> days)
        {
            for (let h in days)
                if (h.month == mMonth)
                    mHolidays.Add(h);
        }

        bool IsHoliday(int day, out StringView name)
        {
            name = default;
            for (let h in ref mHolidays)
            {
                if (h.day == day)
                {
                    name = h.name;
                    return true;
                }
            }
            return false;
        }

        public override void ToString(String str)
        {
            let title = scope String();
            First.ToString(title, "MMMM yyyy");
            str.Append(' ', (21 - title.Length) / 2);
            str.Append(title);
            str.Append("\n Mo Tu We Th Fr Sa Su\n");
            // Monday first.
            int col = ((int)First.DayOfWeek + 6) % 7;
            str.Append(' ', col * 3);
            for (int day in 1...Days)
            {
                let mark = IsHoliday(day, ?) ? '*' : ' ';
                str.AppendF($"{mark}{day,2}");
                if (++col == 7)
                {
                    str.Append('\n');
                    col = 0;
                }
            }
            if (col != 0)
                str.Append('\n');
            for (let h in mHolidays)
                str.AppendF($"* {h.name} ({DateTime(mYear, h.month, h.day).DayOfWeek})\n");
        }
    }

    class Program
    {
        static DateTime Easter(int y)
        {
            int a = y % 19, b = y / 100, c = y % 100;
            int d = b / 4, e = b % 4, f = (b + 8) / 25;
            int g = (b - f + 1) / 3;
            int h = (19 * a + b - d - g + 15) % 30;
            int i = c / 4, k = c % 4;
            int l = (32 + 2 * e + 2 * i - h - k) % 7;
            int m = (a + 11 * h + 22 * l) / 451;
            int n = h + l - 7 * m + 114;
            return .(y, n / 31, n % 31 + 1);
        }

        static int Main()
        {
            let easter = Easter(2024);
            let monday = easter.AddDays(1);
            let page = scope MonthPage(2024, 4);
            page.Mark(.(4, 1, "Easter Monday"), .(5, 1, "May Day"), .(4, 30, "Walpurgis"));
            Seen.Add(page.ToString(.. scope .()));
            Seen.Line(scope $"{easter.Year}-{easter.Month}-{easter.Day} {easter.DayOfWeek}, then {monday.Month}/{monday.Day}");

            let leap = scope MonthPage(2000, 2);
            leap.Mark(.(2, 29, "Leap day"));
            Seen.Add(leap.ToString(.. scope .()));

            int fridays = 0;
            for (DateTime d = .(2024, 1, 13); d.Year < 2027; d = d.AddMonths(1))
                if (d.DayOfWeek case .Friday)
                    fridays++;
            Seen.Line(scope $"{fridays} Fridays the 13th");
            return Seen.Done(
            "     April 2024\n" +
            " Mo Tu We Th Fr Sa Su\n" +
            "* 1  2  3  4  5  6  7\n" +
            "  8  9 10 11 12 13 14\n" +
            " 15 16 17 18 19 20 21\n" +
            " 22 23 24 25 26 27 28\n" +
            " 29*30\n" +
            "* Easter Monday (Monday)\n" +
            "* Walpurgis (Tuesday)\n" +
            "2024-3-31 Sunday, then 4/1\n" +
            "    February 2000\n" +
            " Mo Tu We Th Fr Sa Su\n" +
            "     1  2  3  4  5  6\n" +
            "  7  8  9 10 11 12 13\n" +
            " 14 15 16 17 18 19 20\n" +
            " 21 22 23 24 25 26 27\n" +
            " 28*29\n" +
            "* Leap day (Tuesday)\n" +
            "6 Fridays the 13th\n");
        }
    }
}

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
