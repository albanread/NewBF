// expect: 42
// N42: a table read into objects by the attributes of their fields.
using System;
using System.Collections;
using System.Reflection;

namespace Csv;

[AttributeUsage(.Field, .ReflectAttribute, ReflectUser = .All)]
struct ColumnAttribute : Attribute
{
    public String mName;
    public bool mNeeded;
    public this(String name, bool needed = true) { mName = name; mNeeded = needed; }
}

[Reflect(.All)]
class Bird
{
    [Column("species")]
    public String mSpecies = new .() ~ delete _;
    [Column("seen")]
    public int32 mSeen;
    [Column("length (cm)", false)]
    public float mLength;
    [Column("winter", false)]
    public bool mWinter;

    public override void ToString(String to) => to.AppendF("{} x{} {}cm{}", mSpecies, mSeen, mLength, mWinter ? " in winter" : "");
}

enum ReadError
{
    case NoColumn(String name);
    case BadValue(int line, StringView text);
}

static class Reader
{
    /// One line into its fields; a field in quotes may hold commas, and `""`
    /// is a quote.
    static void Split(StringView line, List<String> to)
    {
        String field = new .();
        bool quoted = false;
        for (int i = 0; i < line.Length; i++)
        {
            let c = line[i];
            if (quoted && c == '"' && i + 1 < line.Length && line[i + 1] == '"')
            {
                field.Append(c);
                i++;
            }
            else if (c == '"')
                quoted = !quoted;
            else if (c == ',' && !quoted)
            {
                to.Add(field);
                field = new .();
            }
            else
                field.Append(c);
        }
        to.Add(field);
    }

    public static Result<void, ReadError> Read<T>(StringView text, List<T> to) where T : class, new
    {
        let columns = scope Dictionary<String, int>();
        let names = scope List<String>();
        defer ClearAndDeleteItems!(names);
        int number = 0;
        for (let line in text.Split('\n', .RemoveEmptyEntries))
        {
            number++;
            if (number == 1)
            {
                Split(line, names);
                for (let name in names)
                    columns[name] = @name.Index;
                for (let field in typeof(T).GetFields())
                    if (field.GetCustomAttribute<ColumnAttribute>() case .Ok(let column))
                        if (column.mNeeded && !columns.ContainsKey(column.mName))
                            return .Err(.NoColumn(column.mName));
                continue;
            }
            let values = scope List<String>();
            defer ClearAndDeleteItems!(values);
            Split(line, values);
            let item = new T();
            to.Add(item);
            for (let field in typeof(T).GetFields())
            {
                if (!(field.GetCustomAttribute<ColumnAttribute>() case .Ok(let column)))
                    continue;
                if (!columns.TryGetValue(column.mName, let at) || at >= values.Count)
                    continue;
                let value = values[at];
                switch (field.FieldType)
                {
                case typeof(String):
                    let own = field.GetValue<String>(item).Value;
                    own.Set(value);
                case typeof(int32):
                    if (!(int32.Parse(value) case .Ok(let n)))
                        return .Err(.BadValue(number, line));
                    field.SetValue(item, n);
                case typeof(float):
                    if (!(float.Parse(value) case .Ok(let f)))
                        return .Err(.BadValue(number, line));
                    field.SetValue(item, f);
                case typeof(bool):
                    field.SetValue(item, value == "yes");
                }
            }
        }
        return .Ok;
    }
}

class Program
{
    static void Try(StringView text)
    {
        let birds = scope List<Bird>();
        defer ClearAndDeleteItems!(birds);
        switch (Reader.Read<Bird>(text, birds))
        {
        case .Ok:
            for (let bird in birds)
                Seen.Line(scope $"{bird}");
        case .Err(.NoColumn(let name)):
            Seen.Line(scope $"there is no column '{name}'");
        case .Err(.BadValue(let line, let what)): Seen.Line(scope $"line {line} is wrong after {birds.Count - 1} good: {what}"); default:
        }
    }

    static int Main()
    {
        Try("species,length (cm),winter,seen\nRobin,14,yes,3\n\"Tern, \"\"common\"\"\",33.5,no,12\nWren,9.5,yes,1\n");
        Try("species,winter\nRobin,yes\n");
        Try("seen,species\n4,Swift\nmany,Rook\n");
        return Seen.Done(
            "Robin x3 14cm in winter\n" +
            "Tern, \"common\" x12 33.5cm\n" +
            "Wren x1 9.5cm in winter\n" +
            "there is no column 'seen'\n" +
            "line 3 is wrong after 1 good: many,Rook\n");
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
