// expect: 42
// N42: text packed and unpacked, checked with a CRC.
using System;
using System.Collections;

namespace Packing;

static class Crc32
{
    static uint32[256] sTable = MakeTable();

    static uint32[256] MakeTable()
    {
        uint32[256] table = ?;
        for (uint32 i < 256)
        {
            var c = i;
            for (int k < 8)
                c = (c & 1 != 0) ? (0xEDB88320 ^ (c >> 1)) : (c >> 1);
            table[i] = c;
        }
        return table;
    }

    public static uint32 Of(Span<uint8> data)
    {
        uint32 crc = uint32.MaxValue;
        for (let b in data)
            crc = sTable[(crc ^ b) & 0xFF] ^ (crc >> 8);
        return ~crc;
    }
}

/// Text kept as plain runs and as copies of what came before.
static class Packer
{
    const int cMinMatch = 4;
    const int cWindow = 255;

    public static void Pack(Span<uint8> from, List<uint8> to)
    {
        int plain = 0;
        int at = 0;

        void Flush()
        {
            while (plain < at)
            {
                let n = Math.Min(at - plain, 127);
                to.Add((.)n);
                to.AddRange(from.Slice(plain, n));
                plain += n;
            }
        }

        while (at < from.Length)
        {
            int bestLength = 0, bestBack = 0;
            for (int back = 1; back <= Math.Min(at, cWindow); back++)
            {
                int length = 0;
                while (length < 127 && at + length < from.Length && from[at + length] == from[at + length - back])
                    length++;
                if (length > bestLength)
                    (bestLength, bestBack) = (length, back);
            }
            if (bestLength < cMinMatch)
            {
                at++;
                continue;
            }
            Flush();
            to.Add((uint8)(0x80 | bestLength));
            to.Add((uint8)bestBack);
            at += bestLength;
            plain = at;
        }
        Flush();
    }

    public static Result<void> Unpack(Span<uint8> from, List<uint8> to)
    {
        var from;
        while (!from.IsEmpty)
        {
            let head = from[0];
            from.RemoveFromStart(1);
            let n = head & 0x7F;
            if (head & 0x80 == 0)
            {
                if (n > from.Length)
                    return .Err;
                to.AddRange(from.Slice(0, n));
                from.RemoveFromStart(n);
            }
            else
            {
                if (from.IsEmpty || from[0] > to.Count)
                    return .Err;
                let back = from[0];
                from.RemoveFromStart(1);
                for (int i < n)
                    to.Add(to[to.Count - back]);
            }
        }
        return .Ok;
    }
}

class Program
{
    static int Main()
    {
        Seen.Line(scope $"{Crc32.Of(StringView("123456789").ToRawData()):X8}");
        let texts = scope StringView[](
            "abcabcabcabcabcabcabcabcabcabc",
            "how much wood would a woodchuck chuck if a woodchuck could chuck wood",
            "no match here",
            "");
        for (let text in texts)
        {
            let packed = scope List<uint8>();
            let back = scope List<uint8>();
            Packer.Pack(text.ToRawData(), packed);
            let ok = Packer.Unpack(packed, back) case .Ok;
            let same = StringView((char8*)back.Ptr, back.Count) == text;
            Seen.Line(scope $"{text.Length,3} -> {packed.Count,3} {ok} {same} {Crc32.Of(back) == Crc32.Of(text.ToRawData())}");
        }
        let bad = scope List<uint8>() { 0x85, 9 };
        Seen.Line(scope $"{Packer.Unpack(bad, scope .()) case .Err}");
        let longRun = scope List<uint8>();
        for (int i < 1000)
            longRun.Add((.)(i % 7 == 0 ? 'x' : 'y'));
        let packed = scope List<uint8>();
        Packer.Pack(longRun, packed);
        let back = scope List<uint8>();
        Packer.Unpack(packed, back).IgnoreError();
        Seen.Line(scope $"{longRun.Count} -> {packed.Count}, {Crc32.Of(longRun) == Crc32.Of(back)}");
        return Seen.Done(
            "CBF43926\n" +
            " 30 ->   6 True True True\n" +
            " 69 ->  44 True True True\n" +
            " 13 ->  14 True True True\n" +
            "  0 ->   0 True True True\n" +
            "True\n" +
            "1000 -> 21, True\n");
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
