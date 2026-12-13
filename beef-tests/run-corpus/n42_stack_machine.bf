// expect: 42
// N42: an assembler and the machine that runs its code.
using System;
using System.Collections;

namespace Machine;

enum Op
{
    case Push(int64 n);
    case Load(uint8 slot);
    case Store(uint8 slot);
    case Math(function int64(int64 a, int64 b) does, char8 sign);
    case Jump(int32 to);
    case JumpIfZero(int32 to);
    case Print(StringView text);
    case Call(int32 to);
    case Return;
    case Stop;
}

[CRepr]
struct Header
{
    public uint32 mMagic;
    public uint16 mOps;
    public uint8 mSlots;
}

class Assembler
{
    public List<Op> mOps = new .() ~ delete _;
    Dictionary<StringView, int32> mLabels = new .() ~ delete _;
    List<(int at, StringView label)> mOpen = new .() ~ delete _;

    static int64 Add(int64 a, int64 b) => a + b;
    static int64 Less(int64 a, int64 b) => a < b ? 1 : 0;

    public Result<void, (int line, StringView word)> Assemble(StringView text)
    {
        int line = 0;
        for (var part in text.Split('\n'))
        {
            line++;
            part.Trim();
            if (part.IsEmpty)
                continue;
            if (part.EndsWith(':'))
            {
                mLabels[part[...^2]] = (.)mOps.Count;
                continue;
            }
            let space = part.IndexOf(' ');
            StringView word = space < 0 ? part : part[..<space];
            StringView rest = space < 0 ? "" : part[(space + 1)...];
            Op op;
            switch (word)
            {
            case "push": op = .Push(int64.Parse(rest));
            case "load": op = .Load((.)(rest[0] - 'a'));
            case "store": op = .Store((.)(rest[0] - 'a'));
            case "add": op = .Math(=> Add, '+');
            case "mul": op = .Math((a, b) => a * b, '*');
            case "sub": op = .Math((a, b) => a - b, '-');
            case "less": op = .Math(=> Less, '<');
            case "print": op = .Print(rest);
            case "jump", "jz", "call":
                mOpen.Add((mOps.Count, rest));
                op = word == "jump" ? .Jump(0) : word == "jz" ? .JumpIfZero(0) : .Call(0);
            case "ret": op = .Return;
            case "stop": op = .Stop;
            default: return .Err((line, word));
            }
            mOps.Add(op);
        }
        for (let (at, label) in mOpen)
        {
            if (!mLabels.TryGetValue(label, let to))
                return .Err((0, label));
            switch (mOps[at])
            {
            case .Jump: mOps[at] = .Jump(to);
            case .JumpIfZero: mOps[at] = .JumpIfZero(to);
            case .Call: mOps[at] = .Call(to);
            default: Runtime.FatalError();
            }
        }
        return .Ok;
    }
}

class Program
{
    static int Run(List<Op> ops, String output)
    {
        int64[26] slots = default;
        let stack = scope List<int64>();
        let calls = scope List<int32>();
        int steps = 0;
        for (int32 at = 0; at < ops.Count; at++)
        {
            steps++;
            switch (ops[at])
            {
            case .Push(let n): stack.Add(n);
            case .Load(let slot): stack.Add(slots[slot]);
            case .Store(let slot): slots[slot] = stack.PopBack();
            case .Math(let does, ?):
                let b = stack.PopBack();
                stack.Back = does(stack.Back, b);
            case .Jump(let to): at = to - 1;
            case .JumpIfZero(let to) when stack.PopBack() == 0: at = to - 1;
            case .JumpIfZero:
            case .Print(let text): output.AppendF("{}{} ", text, stack.PopBack());
            case .Call(let to):
                calls.Add(at);
                at = to - 1;
            case .Return: at = calls.PopBack();
            case .Stop: return steps;
            }
        }
        return steps;
    }

    static int Main()
    {
        let source = """
            push 1
            store f
            push 5
            store n
            again:
            load n
            jz done
            load f
            load n
            mul
            store f
            load n
            push 1
            sub
            store n
            jump again
            done:
            load f
            print f=
            push 7
            call square
            print sq=
            push 3
            push 4
            less
            print less=
            stop
            square:
            store x
            load x
            load x
            mul
            ret
            """;
        let program = scope Assembler();
        if (program.Assemble(source) case .Err(let err))
        {
            Seen.Line(scope $"line {err.line}: {err.word}");
            return 1;
        }
        let output = scope String();
        let steps = Run(program.mOps, output);
        Seen.Line(scope $"{output}in {steps} steps of {program.mOps.Count} ops");
        int maths = 0;
        for (let op in program.mOps)
            if (op case .Math(?, '*'))
                maths++;
        Seen.Line(scope $"{maths} products; {program.mOps[0]}, {program.mOps[5]}; {sizeof(Header)}");
        for (let bad in StringView[?]("push 1\nfly 2", "jump nowhere"))
            if (scope Assembler().Assemble(bad) case .Err(let at))
                Seen.Line(scope $"refused: {at.word} ({at.line})");
        return Seen.Done(
            "f=120 sq=49 less=1 in 76 steps of 30 ops\n" +
            "2 products; Push(1), JumpIfZero(15); 8\n" +
            "refused: fly (2)\n" +
            "refused: nowhere (0)\n");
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
