// expect: 42
// N42: the attributes of fields, methods and types asked for at run time.
using System;
using System.Reflection;

namespace Shop.Model
{
    [AttributeUsage(.Field | .Method | .Class | .Struct, .ReflectAttribute, ReflectUser = .All)]
    struct LabelAttribute : this(String text, int order = 0), Attribute
    {
        public bool hidden;
    }

    class MarkAttribute : Attribute
    {
        public int mN;
        public this(int n) { mN = n; }
    }

    [Reflect(.All), Label("an item", 7)]
    class Item
    {
        [Label("name", 2)]
        public String mName;
        [Label("price", 1, hidden = true), Mark(5)]
        public float mPrice;
        public int mCount;

        [Label("sell")]
        public void Sell() { }
        [Reflect]
        public void Keep() { }

        [Reflect(.All)]
        class Part
        {
            [Label("part")]
            int32 mId;
        }
        public static Type PartType => typeof(Part);
    }
}

namespace Shop
{
    using Shop.Model;

    class Program
    {
        static void Show(Type type)
        {
            if (type.GetCustomAttribute<LabelAttribute>() case .Ok(let l))
                Seen.Line(scope $"{l.text} {l.order}");
            else
                Seen.Line("no label");
            for (let field in type.GetFields())
            {
                Seen.Add(scope $"  {field.Name}");
                if (field.GetCustomAttribute<LabelAttribute>() case .Ok(let a))
                    Seen.Add(scope $": {a.text} {a.order} {a.hidden}");
                Seen.Line(field.HasCustomAttribute<MarkAttribute>() ? " marked" : "");
            }
        }

        static int Main()
        {
            Show(typeof(Item));
            Show(Item.PartType);
            for (let m in typeof(Item).GetMethods())
            {
                if (m.Name != "Sell" && m.Name != "Keep")
                    continue;
                let label = m.GetCustomAttribute<LabelAttribute>();
                Seen.Line(scope $"{m.Name} {m.HasCustomAttribute<LabelAttribute>()} {label case .Ok ? label.Value.text : "-"}");
            }
            return Seen.Done(
            "an item 7\n" +
            "  mName: name 2 False\n" +
            "  mPrice: price 1 True marked\n" +
            "  mCount\n" +
            "no label\n" +
            "  mId: part 0 False\n" +
            "Keep False -\n" +
            "Sell True sell\n");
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
