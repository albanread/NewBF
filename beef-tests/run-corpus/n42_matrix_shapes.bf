// expect: 42
// N42: matrices whose sizes are const parameters, inferred from the arguments.
using System;
using System.Collections;

namespace Maths
{
    struct Matrix<T, R, C>
        where T : operator T + T, operator T - T, operator T * T
        where R : const int
        where C : const int
    {
        public T[R * C] mCells;

        public this() { mCells = default; }

        public this(params Span<T> cells)
        {
            mCells = default;
            Runtime.Assert(cells.Length == R * C);
            for (let i < cells.Length)
                mCells[i] = cells[i];
        }

        public T this[int r, int c]
        {
            get => mCells[r * C + c];
            set mut => mCells[r * C + c] = value;
        }

        public const int Rows = R;
        public const int Columns = C;

        public Matrix<T, C, R> Turned()
        {
            Matrix<T, C, R> to = .();
            for (int r < R)
                for (int c < C)
                    to[c, r] = this[r, c];
            return to;
        }

        public static Self operator+(Self a, Self b)
        {
            Self sum = .();
            for (int i < R * C)
                sum.mCells[i] = a.mCells[i] + b.mCells[i];
            return sum;
        }

        public static Self operator-(Self a, Self b)
        {
            Self sum = .();
            for (int i < R * C)
                sum.mCells[i] = a.mCells[i] - b.mCells[i];
            return sum;
        }

        public static bool operator==(Self a, Self b)
        {
            for (int i < R * C)
                if (a.mCells[i] != b.mCells[i])
                    return false;
            return true;
        }

        public Matrix<T, R, K> Times<K>(Matrix<T, C, K> by) where K : const int
        {
            Matrix<T, R, K> to = .();
            for (int r < R)
                for (int k < K)
                {
                    T sum = default;
                    for (int c < C)
                        sum = sum + this[r, c] * by[c, k];
                    to[r, k] = sum;
                }
            return to;
        }

        public override void ToString(String to)
        {
            for (int r < R)
            {
                to.Append(r == 0 ? "[" : " | ");
                for (int c < C)
                {
                    if (c > 0)
                        to.Append(' ');
                    to.Append(scope $"{this[r, c]}");
                }
            }
            to.Append(']');
        }
    }

    static class Matrices
    {
        public static Matrix<T, N, N> Unit<T, N>(T one) where T : operator T + T, operator T - T, operator T * T where N : const int
        {
            Matrix<T, N, N> m = .();
            for (int i < N)
                m[i, i] = one;
            return m;
        }

        public static Matrix<int, 2, 2> Power(Matrix<int, 2, 2> m, int n)
        {
            var m;
            var n;
            var result = Unit<int, 2>(1);
            while (n > 0)
            {
                if (n & 1 != 0)
                    result = result.Times(m);
                m = m.Times(m);
                n >>= 1;
            }
            return result;
        }
    }
}

namespace Program
{
    using Maths;
    typealias Square = Matrix<int, 2, 2>;

    class Program
    {
        static int Main()
        {
            let a = Matrix<int, 2, 3>(1, 2, 3, 4, 5, 6);
            let b = a.Turned();
            Seen.Line(scope $"{a} turned {b}");
            Seen.Line(scope $"{a.Times(b)} and {b.Times(a)}");
            Square fib = .(1, 1, 1, 0);
            for (let n in int[?](1, 10, 30))
                Seen.Line(scope $"fib {n} = {Matrices.Power(fib, n)[0, 1]}");
            Seen.Line(scope $"{fib - fib == Square()} {fib + fib} {Square.Rows}x{Square.Columns} {sizeof(Square)}");
            let half = Matrix<float, 1, 2>(0.5f, 1.5f);
            Seen.Line(scope $"{half.Times(half.Turned())[0, 0]} {Matrices.Unit<float, 3>(1.0f)}");
            return Seen.Done(
            "[1 2 3 | 4 5 6] turned [1 4 | 2 5 | 3 6]\n" +
            "[14 32 | 32 77] and [17 22 27 | 22 29 36 | 27 36 45]\n" +
            "fib 1 = 1\n" +
            "fib 10 = 55\n" +
            "fib 30 = 832040\n" +
            "True [2 2 | 2 0] 2x2 32\n" +
            "2.5 [1 0 0 | 0 1 0 | 0 0 1]\n");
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
