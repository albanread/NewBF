// expect: 42
// N42: polynomials over fractions.
using System;
using System.Collections;

namespace Algebra;

struct Rational : IHashable, IOpComparable
{
    public readonly int mTop;
    public readonly int mBottom;

    public this(int top, int bottom = 1)
    {
        Runtime.Assert(bottom != 0);
        let by = Gcd(Math.Abs(top), Math.Abs(bottom)) * Math.Sign(bottom);
        mTop = top / by;
        mBottom = bottom / by;
    }

    static int Gcd(int a, int b) => b == 0 ? Math.Max(a, 1) : Gcd(b, a % b);

    public static Rational operator+(Rational a, Rational b) => .(a.mTop * b.mBottom + b.mTop * a.mBottom, a.mBottom * b.mBottom);
    public static Rational operator-(Rational a, Rational b) => a + -b;
    public static Rational operator-(Rational a) => .(-a.mTop, a.mBottom);
    public static Rational operator*(Rational a, Rational b) => .(a.mTop * b.mTop, a.mBottom * b.mBottom);
    public static Rational operator/(Rational a, Rational b) => .(a.mTop * b.mBottom, a.mBottom * b.mTop);
    public static int operator<=>(Rational a, Rational b) => a.mTop * b.mBottom <=> b.mTop * a.mBottom;
    public static implicit operator Rational(int n) => .(n);
    public static explicit operator double(Rational r) => (double)r.mTop / r.mBottom;

    public int GetHashCode() => mTop * 31 + mBottom;

    public override void ToString(String to)
    {
        to.AppendF("{}", mTop);
        if (mBottom != 1)
            to.AppendF("/{}", mBottom);
    }
}

/// A polynomial: the coefficient of each power, from 0 up.
class Polynomial
{
    List<Rational> mBy = new .() ~ delete _;

    public this(params Span<Rational> by)
    {
        mBy.AddRange(by);
        Trim();
    }

    void Trim()
    {
        while (!mBy.IsEmpty && mBy.Back == 0)
            mBy.PopBack();
    }

    public int Degree => mBy.Count - 1;
    public Rational this[int power] => power < mBy.Count ? mBy[power] : 0;

    public Rational At(Rational x)
    {
        Rational sum = 0;
        for (let by in mBy.Reversed)
            sum = sum * x + by;
        return sum;
    }

    public Polynomial Times(Polynomial other)
    {
        let to = new Polynomial();
        if (mBy.IsEmpty || other.mBy.IsEmpty)
            return to;
        for (int i < mBy.Count + other.mBy.Count - 1)
            to.mBy.Add(0);
        for (let a in mBy)
            for (let b in other.mBy)
                to.mBy[@a.Index + @b.Index] += a * b;
        return to;
    }

    public Polynomial Derived()
    {
        let to = new Polynomial();
        for (int i = 1; i < mBy.Count; i++)
            to.mBy.Add(mBy[i] * i);
        return to;
    }

    public override void ToString(String to)
    {
        bool first = true;
        for (int i = Degree; i >= 0; i--)
        {
            var by = mBy[i];
            if (by == 0)
                continue;
            if (!first)
                to.Append(by < 0 ? " - " : " + ");
            else if (by < 0)
                to.Append('-');
            first = false;
            if (by < 0)
                by = -by;
            if (by != 1 || i == 0)
                by.ToString(to);
            switch (i)
            {
            case 0:
            case 1: to.Append('x');
            default: to.AppendF("x^{}", i);
            }
        }
        if (first)
            to.Append('0');
    }
}

class Program
{
    static int Main()
    {
        Rational half = .(1, 2);
        Rational third = .(-2, -6);
        Seen.Line(scope $"{half + third} {half - third} {half * third} {half / third} {(double)(half + 1)} {half > third}");
        let p = scope Polynomial(-1, 0, half, 2);
        let q = scope Polynomial(1, -1);
        let product = p.Times(q);
        defer delete product;
        let slope = product.Derived();
        defer delete slope;
        Seen.Line(scope $"({p}) * ({q}) = {product}");
        Seen.Line(scope $"its slope is {slope}, of degree {slope.Degree}");
        Seen.Line(scope $"at 1/2: {product.At(half)} = {p.At(half) * q.At(half)}; at 3: {product.At(3)}");
        let seen = scope Dictionary<Rational, StringView>();
        seen[.(2, 4)] = "a half";
        seen[7] = "seven";
        Seen.Line(scope $"{seen[half]}, {seen[.(14, 2)]}, {seen.ContainsKey(third)}");
        let sorted = scope List<Rational>() { half, -3, third, .(5, 4) };
        sorted.Sort();
        for (let r in sorted)
            Seen.Add(scope $"{r} ");
        Seen.Line();
        return Seen.Done(
            "5/6 1/6 1/6 3/2 1.5 True\n" +
            "(2x^3 + 1/2x^2 - 1) * (-x + 1) = -2x^4 + 3/2x^3 + 1/2x^2 + x - 1\n" +
            "its slope is -8x^3 + 9/2x^2 + x + 1, of degree 3\n" +
            "at 1/2: -5/16 = -5/16; at 3: -115\n" +
            "a half, seven, False\n" +
            "-3 1/3 1/2 5/4 \n");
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
