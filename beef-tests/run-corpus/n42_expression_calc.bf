// expect: 42
// N42: a calculator with names, its errors as an enum.
using System;
using System.Collections;

namespace Calc;

enum Token
{
    case Number(double value);
    case Name(StringView name);
    case Operator(char8 op);
    case End;
}

enum CalcError
{
    case UnknownName(String name);
    case Unexpected(char8 c, int at);
    case DivideByZero;
    case Unfinished;

    public void Dispose() mut
    {
        if (this case .UnknownName(let name))
            delete name;
    }
}

class Lexer
{
    StringView mText;
    int mPos;
    public int Pos => mPos;

    public this(StringView text) { mText = text; }

    public Result<Token, CalcError> Next()
    {
        while (mPos < mText.Length && mText[mPos].IsWhiteSpace)
            mPos++;
        if (mPos >= mText.Length)
            return .Ok(.End);
        let start = mPos;
        let c = mText[mPos++];
        switch (c)
        {
        case '0': fallthrough;
        case '1', '2', '3', '4', '5', '6', '7', '8', '9', '.':
            while (mPos < mText.Length && (mText[mPos].IsDigit || mText[mPos] == '.'))
                mPos++;
            return .Ok(.Number(double.Parse(mText[start..<mPos]).GetValueOrDefault()));
        case '+', '-', '*', '/', '^', '(', ')', '=':
            return .Ok(.Operator(c));
        case when c.IsLetter:
            while (mPos < mText.Length && mText[mPos].IsLetterOrDigit)
                mPos++;
            return .Ok(.Name(mText[start..<mPos]));
        default:
            return .Err(.Unexpected(c, start));
        }
    }
}

class Calculator
{
    Dictionary<String, double> mNames = new .() { (new String("pi"), 3.14159265) } ~ DeleteDictionaryAndKeys!(_);
    Lexer mLexer;
    Token mToken;

    Result<void, CalcError> Advance()
    {
        mToken = Try!(mLexer.Next());
        return .Ok;
    }

    static int Level(char8 op)
    {
        switch (op)
        {
        case '+', '-': return 1;
        case '*', '/': return 2;
        case '^': return 3;
        default: return 0;
        }
    }

    Result<double, CalcError> Primary()
    {
        let token = mToken;
        Try!(Advance());
        switch (token)
        {
        case .Number(let value):
            return value;
        case .Name(let name):
            if (mNames.TryGetAlt(name, ?, let value))
                return value;
            return .Err(.UnknownName(new String(name)));
        case .Operator('-'):
            return -Try!(Binary(3));
        case .Operator('('):
            let inner = Try!(Binary(1));
            if (mToken case .Operator(')'))
                Try!(Advance());
            else
                return .Err(.Unfinished);
            return inner;
        case .Operator(let op):
            return .Err(.Unexpected(op, mLexer.Pos));
        case .End:
            return .Err(.Unfinished);
        }
    }

    Result<double, CalcError> Binary(int level)
    {
        var left = Try!(Primary());
        while (mToken case .Operator(let op) && Level(op) >= level && Level(op) > 0)
        {
            Try!(Advance());
            let right = Try!(Binary(op == '^' ? 3 : Level(op) + 1));
            switch (op)
            {
            case '+': left += right;
            case '-': left -= right;
            case '*': left *= right;
            case '/':
                if (right == 0)
                    return .Err(.DivideByZero);
                left /= right;
            case '^': left = Math.Pow(left, right);
            }
        }
        return left;
    }

    public Result<double, CalcError> Run(StringView line)
    {
        StringView text = line, target = default;
        let eq = line.IndexOf('=');
        if (eq >= 0)
        {
            target = line[0..<eq]..Trim();
            text = line[(eq + 1)...];
        }
        mLexer = scope .(text);
        Try!(Advance());
        let value = Try!(Binary(1));
        if (!target.IsEmpty)
        {
            if (mNames.TryAdd(scope:: String(target), let key, let slot))
                *key = new String(target);
            *slot = value;
        }
        return value;
    }
}

class Program
{
    static int Main()
    {
        let calc = scope Calculator();
        for (let line in "1 + 2 * 3;r = 2 ^ 3 ^ 2;(r - 12) / 4;area = pi * 2^2;-area + 1;8 / (4 - 2 * 2);what + 1;3 $ 4;(1 + 2".Split(';'))
        {
            switch (calc.Run(line))
            {
            case .Ok(let value):
                Seen.Line(scope $"{line} -> {value:0.###}");
            case .Err(.UnknownName(let name)):
                Seen.Line(scope $"{line} -> nothing is called {name}");
                delete name;
            case .Err(.Unexpected(let c, let at)):
                Seen.Line(scope $"{line} -> '{c}' at {at}");
            case .Err(let other):
                Seen.Line(scope $"{line} -> {other}");
            }
        }
        return Seen.Done(
            "1 + 2 * 3 -> 7\n" +
            "r = 2 ^ 3 ^ 2 -> 512\n" +
            "(r - 12) / 4 -> 125\n" +
            "area = pi * 2^2 -> 12.566\n" +
            "-area + 1 -> -11.566\n" +
            "8 / (4 - 2 * 2) -> DivideByZero\n" +
            "what + 1 -> nothing is called what\n" +
            "3 $ 4 -> '$' at 2\n" +
            "(1 + 2 -> Unfinished\n");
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
