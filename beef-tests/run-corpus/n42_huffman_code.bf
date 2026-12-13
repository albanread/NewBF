// expect: 42
// N42: a Huffman code made, used and undone.
using System;
using System.Collections;

namespace Huffman;

abstract class Node
{
    public int mWeight;
    public int mOrder;
    public abstract void Walk(String prefix, delegate void(char8, StringView) found);

    public static int operator <=>(Node a, Node b)
    {
        let c = a.mWeight <=> b.mWeight;
        return c != 0 ? c : a.mOrder <=> b.mOrder;
    }
}

class Leaf : Node
{
    public char8 mChar;
    public override void Walk(String prefix, delegate void(char8, StringView) found)
    {
        found(mChar, prefix.IsEmpty ? "0" : prefix);
    }
}

class Branch : Node
{
    public Node mLeft ~ delete _;
    public Node mRight ~ delete _;

    public this(Node l, Node r)
    {
        mLeft = l;
        mRight = r;
        mWeight = l.mWeight + r.mWeight;
    }

    public override void Walk(String prefix, delegate void(char8, StringView) found)
    {
        for (let (bit, node) in (char8, Node)[2](('0', mLeft), ('1', mRight)))
        {
            prefix.Append(bit);
            node.Walk(prefix, found);
            prefix.RemoveFromEnd(1);
        }
    }
}

class BitWriter
{
    public List<uint8> mBytes = new .() ~ delete _;
    public int mBits;

    public void Write(bool bit)
    {
        if (mBits % 8 == 0)
            mBytes.Add(0);
        if (bit)
            mBytes.Back |= (uint8)(0x80 >> (mBits % 8));
        mBits++;
    }

    public bool this[int i] => mBytes[i / 8] & (0x80 >> (i % 8)) != 0;
}

class Code
{
    public Node mRoot ~ delete _;
    public Dictionary<char8, String> mCodes = new .() ~ DeleteDictionaryAndValues!(_);

    public this(StringView text)
    {
        int[256] counts = default;
        for (let c in text.RawChars)
            counts[(uint8)c]++;

        List<Node> heap = scope .();
        int order = 0;
        for (int i < 256)
            if (counts[i] != 0)
                heap.Add(new Leaf() { mChar = (char8)i, mWeight = counts[i], mOrder = order++ });
        while (heap.Count > 1)
        {
            heap.Sort(scope (a, b) => b <=> a);
            let a = heap.PopBack();
            let b = heap.PopBack();
            heap.Add(new Branch(a, b) { mOrder = order++ });
        }
        mRoot = heap[0];
        mRoot.Walk(scope .(), scope (c, code) => { mCodes[c] = new String(code); });
    }

    public void Encode(StringView text, BitWriter to)
    {
        for (let c in text.RawChars)
            for (let b in mCodes[c].RawChars)
                to.Write(b == '1');
    }

    public void Decode(BitWriter from, String to)
    {
        int at = 0;
        while (at < from.mBits)
        {
            var node = mRoot;
            while (let branch = node as Branch)
                node = from[at++] ? branch.mRight : branch.mLeft;
            to.Append(((Leaf)node).mChar);
        }
    }
}

class Program
{
    static int Main()
    {
        let text = "she sells sea shells by the sea shore";
        let code = scope Code(text);
        let keys = scope List<char8>();
        for (let k in code.mCodes.Keys)
            keys.Add(k);
        keys.Sort(scope (a, b) =>
            {
                let d = code.mCodes[a].Length - code.mCodes[b].Length;
                return d != 0 ? d : (int)a - (int)b;
            });
        for (let k in keys)
            Seen.Line(scope $"'{k}' {code.mCodes[k]}");
        let bits = scope BitWriter();
        code.Encode(text, bits);
        Seen.Line(scope $"{bits.mBits} bits, {bits.mBytes.Count} bytes of {text.Length}");
        for (let b in bits.mBytes[0..<4])
            Seen.Add(scope $"{b:X2} ");
        Seen.Line();
        let back = code.Decode(bits, .. scope String());
        Seen.Line(back == text ? "same" : "different");
        return Seen.Done(
            "'s' 01\n" +
            "' ' 110\n" +
            "'e' 111\n" +
            "'h' 001\n" +
            "'l' 100\n" +
            "'a' 0001\n" +
            "'y' 0000\n" +
            "'b' 10100\n" +
            "'o' 10101\n" +
            "'r' 10110\n" +
            "'t' 10111\n" +
            "114 bits, 15 bytes of 37\n" +
            "4F CF 91 CF \n" +
            "same\n");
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
