// expect: 42
// N42: a matcher of small patterns, with groups.
using System;
using System.Collections;

namespace Matching;

/// A small pattern: letters, `.`, `[a-z]`, `*`, `+`, `?`, `^`, `$`, `(…)`, `|`.
abstract class Part
{
    public Part mNext;
    public abstract bool Match(Run run, int at);
    protected bool Next(Run run, int at) => mNext == null ? run.End(at) : mNext.Match(run, at);
}

class Run
{
    public StringView mText;
    public int mEnd = -1;
    public int[2][4] mGroups;
    public int mSteps;

    public bool End(int at)
    {
        mEnd = at;
        return true;
    }
}

class CharSet : Part
{
    public bool[128] mHas;
    public override bool Match(Run run, int at)
    {
        run.mSteps++;
        return at < run.mText.Length && mHas[(uint8)run.mText[at] & 127] && Next(run, at + 1);
    }
}

class Edge : Part
{
    bool mStart;
    public this(bool start) { mStart = start; }
    public override bool Match(Run run, int at) => at == (mStart ? 0 : run.mText.Length) && Next(run, at);
}

class Many : Part
{
    public CharSet mOf;
    int mLeast, mMost;
    public this(CharSet of, int least, int most) { mOf = of; mLeast = least; mMost = most; }

    public override bool Match(Run run, int at)
    {
        int n = 0;
        while (n < mMost && at + n < run.mText.Length && mOf.mHas[(uint8)run.mText[at + n] & 127])
            n++;
        for (; n >= mLeast; n--)
            if (Next(run, at + n))
                return true;
        return false;
    }
}

class Mark : Part
{
    int mGroup, mEnd;
    public this(int group, int end) { mGroup = group; mEnd = end; }
    public override bool Match(Run run, int at)
    {
        let was = run.mGroups[mGroup][mEnd];
        run.mGroups[mGroup][mEnd] = at;
        if (Next(run, at))
            return true;
        run.mGroups[mGroup][mEnd] = was;
        return false;
    }
}

class Pattern
{
    List<Part> mAll = new .() ~ DeleteContainerAndItems!(_);
    List<Part> mWays = new .() ~ delete _;

    T Keep<T>(T part) where T : Part
    {
        mAll.Add(part);
        return part;
    }

    public this(StringView text)
    {
        for (let way in text.Split('|'))
            mWays.Add(Parse(way));
    }

    Part Parse(StringView text)
    {
        Part first = null;
        Part last = null;
        int groups = 0;
        void Add(Part part)
        {
            if (last == null)
                first = part;
            else
                last.mNext = part;
            last = part;
        }

        for (int i = 0; i < text.Length; i++)
        {
            switch (text[i])
            {
            case '^': Add(Keep(new Edge(true)));
            case '$': Add(Keep(new Edge(false)));
            case '(': Add(Keep(new Mark(++groups, 0)));
            case ')': Add(Keep(new Mark(groups, 1)));
            case let c:
                let set = Keep(new CharSet());
                if (c == '.')
                    set.mHas.SetAll(true);
                else if (c == '[')
                {
                    while (text[++i] != ']')
                    {
                        let from = text[i];
                        var to = from;
                        if (text[i + 1] == '-')
                            to = text[i += 2];
                        for (var x = from; x <= to; x++)
                            set.mHas[(uint8)x] = true;
                    }
                }
                else
                    set.mHas[(uint8)(c == '\\' ? text[++i] : c)] = true;
                switch (i + 1 < text.Length ? text[i + 1] : '\0')
                {
                case '*': i++; Add(Keep(new Many(set, 0, int.MaxValue)));
                case '+': i++; Add(Keep(new Many(set, 1, int.MaxValue)));
                case '?': i++; Add(Keep(new Many(set, 0, 1)));
                default: Add(set);
                }
            }
        }
        return first;
    }

    public bool Find(StringView text, out int from, Run run)
    {
        run.mText = text;
        for (from = 0; from <= text.Length; from++)
            for (let way in mWays)
                if (way.Match(run, from))
                    return true;
        return false;
    }
}

class Program
{
    static void Try(StringView pattern, params StringView[] texts)
    {
        let compiled = scope Pattern(pattern);
        Seen.Line(pattern);
        for (let text in texts)
        {
            let run = scope Run();
            if (compiled.Find(text, let from, run))
            {
                Seen.Add(scope $"  '{text}' at {from}: '{text[from..<run.mEnd]}'");
                let group = run.mGroups[1];
                if (group[1] > group[0])
                    Seen.Add(scope $" with '{text[group[0]..<group[1]]}'");
                Seen.Line();
            }
            else
                Seen.Line(scope $"  '{text}' not");
        }
    }

    static int Main()
    {
        Try("colou?r", "my colour", "color me", "colr");
        Try("^([a-z]+)@[a-z.]+$", "ann@mail.example", "Ann@mail", "bob@");
        Try("[0-9]+\\.?[0-9]*|none", "costs 12.50 now", "there is none", "nothing");
        Try("a.*b", "xaabbbx");
        return Seen.Done(
            "colou?r\n" +
            "  'my colour' at 3: 'colour'\n" +
            "  'color me' at 0: 'color'\n" +
            "  'colr' not\n" +
            "^([a-z]+)@[a-z.]+$\n" +
            "  'ann@mail.example' at 0: 'ann@mail.example' with 'ann'\n" +
            "  'Ann@mail' not\n" +
            "  'bob@' not\n" +
            "[0-9]+\\.?[0-9]*|none\n" +
            "  'costs 12.50 now' at 6: '12.50'\n" +
            "  'there is none' at 9: 'none'\n" +
            "  'nothing' not\n" +
            "a.*b\n" +
            "  'xaabbbx' at 1: 'aabbb'\n");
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
