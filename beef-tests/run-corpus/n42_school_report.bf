// expect: 42
// N42: marks averaged on threads, through interfaces and a mixin.
using System;
using System.Collections;
using System.Threading;

namespace School;

interface IScored
{
    float Score { get; }
    String Name { get; }
}

struct Average
{
    float mSum;
    int mCount;

    public void Add(float value) mut
    {
        mSum += value;
        mCount++;
    }

    public float? Value => mCount == 0 ? null : mSum / mCount;

    public static Average operator+(Average a, Average b)
    {
        var a;
        a.mSum += b.mSum;
        a.mCount += b.mCount;
        return a;
    }
}

enum Grade : uint8
{
    case Fail;
    case Pass;
    case Good;
    case Excellent;

    public static Grade Of(float score)
    {
        switch (score)
        {
        case when score >= 85: return .Excellent;
        case when score >= 65: return .Good;
        case when score >= 40: return .Pass;
        default: return .Fail;
        }
    }

    public StringView Word
    {
        get
        {
            switch (this)
            {
            case .Excellent: return "excellent";
            case .Good: return "good";
            case .Pass: return "a pass";
            case .Fail: return "not yet";
            }
        }
    }
}

class Pupil : IScored
{
    append String mName;
    append List<float> mMarks;

    [AllowAppend]
    public this(StringView name, params Span<float> marks)
    {
        mName.Set(name);
        mMarks.AddRange(marks);
    }

    public String Name => mName;
    public float Score
    {
        get
        {
            Average all = default;
            for (let mark in mMarks)
                all.Add(mark);
            return all.Value ?? 0;
        }
    }
}

class Form : IScored
{
    String mName;
    public List<Pupil> mPupils = new .() ~ DeleteContainerAndItems!(_);
    public this(String name) { mName = name; }
    public String Name => mName;

    public float Score
    {
        get
        {
            Average all = .();
            for (let p in mPupils)
                all.Add(p.Score);
            return all.Value.GetValueOrDefault();
        }
    }
}

static class Report
{
    public static T Best<T>(Span<T> of) where T : IScored
    {
        T best = of[0];
        for (let one in of.Slice(1))
            if (one.Score > best.Score)
                best = one;
        return best;
    }

    public static mixin Line(IScored one, String to)
    {
        let grade = Grade.Of(one.Score);
        to.AppendF("{0,-8}{1,6:0.0}  {2}\n", one.Name, one.Score, grade.Word);
    }

    public static void Write(Form form, String to)
    {
        Line!(form, to);
        let order = scope List<Pupil>(form.mPupils.GetEnumerator());
        order.Sort(scope (a, b) => b.Score <=> a.Score);
        for (let p in order)
        {
            to.Append("  ");
            Line!(p, to);
        }
    }
}

class Program
{
    static int Main()
    {
        let forms = scope List<Form>();
        defer ClearAndDeleteItems!(forms);
        forms.Add(new .("3A"));
        forms.Back.mPupils.Add(new .("Ada", 91, 88, 95));
        forms.Back.mPupils.Add(new .("Bo", 35, 42));
        forms.Back.mPupils.Add(new .("Cy"));
        forms.Add(new .("3B"));
        forms[1].mPupils.Add(new Pupil("Di", 70, 64.5f, 81));
        forms[1].mPupils.Add(new Pupil("Ed", 39.5f));

        String[] pages = scope .[forms.Count];
        let workers = scope Thread[forms.Count];
        for (let i < forms.Count)
        {
            pages[i] = scope:: .();
            workers[i] = scope:: Thread(new () => Report.Write(forms[i], pages[i]));
            workers[i].Start(false);
        }
        for (let w in workers)
            w.Join();
        for (let page in pages)
            Seen.Add(scope $"{page}");
        let best = Report.Best<Form>(forms);
        Seen.Line(scope $"best: {best.Name}, {Report.Best<Pupil>(best.mPupils).Name}");
        Average none = .();
        Seen.Line(scope $"{none.Value.HasValue} {(none + none).Value ?? -1} {sizeof(Grade)} {Enum.GetCount<Grade>()}");
        return Seen.Done(
            "3A        43.3  a pass\n" +
            "  Ada       91.3  excellent\n" +
            "  Bo        38.5  not yet\n" +
            "  Cy         0.0  not yet\n" +
            "3B        55.7  a pass\n" +
            "  Di        71.8  good\n" +
            "  Ed        39.5  not yet\n" +
            "best: 3B, Di\n" +
            "False -1 1 4\n");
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
