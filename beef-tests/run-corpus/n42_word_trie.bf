// expect: 42
// N42: words counted in a tree of letters, with an enumerator of its own.
using System;
using System.Collections;

namespace Words;

class Trie<V> where V : struct
{
    class Node
    {
        public char8 mLetter;
        public V? mValue;
        public List<Node> mNext ~ DeleteContainerAndItems!(_);

        public Node Find(char8 letter, bool make)
        {
            if (mNext != null)
                for (let n in mNext)
                    if (n.mLetter == letter)
                        return n;
            if (!make)
                return null;
            if (mNext == null)
                mNext = new .();
            let node = new Node() { mLetter = letter };
            int at = 0;
            while (at < mNext.Count && mNext[at].mLetter < letter)
                at++;
            mNext.Insert(at, node);
            return node;
        }
    }

    Node mRoot = new .() ~ delete _;
    public int Count { get; private set; }

    Node Walk(StringView key, bool make = false)
    {
        var at = mRoot;
        for (let c in key.RawChars)
        {
            at = at.Find(c, make);
            if (at == null)
                break;
        }
        return at;
    }

    public ref V this[StringView key]
    {
        get
        {
            let node = Walk(key, true);
            if (!node.mValue.HasValue)
            {
                node.mValue = default(V);
                Count++;
            }
            return ref node.mValue.ValueRef;
        }
    }

    public bool TryGet(StringView key, out V value)
    {
        let node = Walk(key);
        let held = node?.mValue;
        value = held.GetValueOrDefault();
        return held.HasValue;
    }

    public Enumerator StartingWith(StringView prefix) => .(Walk(prefix), prefix);
    public Enumerator GetEnumerator() => StartingWith("");

    public struct Enumerator : IEnumerator<(StringView key, V value)>, IDisposable
    {
        List<(Node node, int next)> mStack;
        String mKey;
        Node mFirst;

        public this(Node start, StringView prefix)
        {
            mStack = new .();
            mKey = new .(prefix);
            mFirst = start;
        }

        public Result<(StringView key, V value)> GetNext() mut
        {
            if (mFirst != null)
            {
                mStack.Add((mFirst, 0));
                mFirst = null;
                if (mStack.Back.node.mValue.HasValue)
                    return .Ok((mKey, mStack.Back.node.mValue.Value));
            }
            while (!mStack.IsEmpty)
            {
                var top = ref mStack.Back;
                if (top.node.mNext == null || top.next >= top.node.mNext.Count)
                {
                    mStack.PopBack();
                    if (!mStack.IsEmpty)
                        mKey.RemoveFromEnd(1);
                    continue;
                }
                let child = top.node.mNext[top.next++];
                mStack.Add((child, 0));
                mKey.Append(child.mLetter);
                if (child.mValue.HasValue)
                    return .Ok((mKey, child.mValue.Value));
            }
            return .Err;
        }

        public void Dispose() mut
        {
            delete mStack;
            delete mKey;
        }
    }
}

class Program
{
    static int Main()
    {
        let text = "the cat and the car that can carry the cart to the canal";
        let words = scope Trie<int>();
        for (let word in text.Split(' '))
            words[word]++;
        for (let (key, value) in words)
            Seen.Add(scope $"{key}:{value} ");
        Seen.Line(scope $"({words.Count})");
        for (let prefix in StringView[?]("ca", "car", "th", "x"))
        {
            Seen.Add(scope $"{prefix}* ->");
            int sum = 0;
            for (let entry in words.StartingWith(prefix))
            {
                Seen.Add(scope $" {entry.key}");
                sum += entry.value;
            }
            Seen.Line(scope $" = {sum}");
        }
        Seen.Line(scope $"{words.TryGet("the", let the)} {the} {words.TryGet("ca", ?)} {words.TryGet("zoo", let zoo)} {zoo}");
        return Seen.Done(
            "and:1 can:1 canal:1 car:1 carry:1 cart:1 cat:1 that:1 the:4 to:1 (10)\n" +
            "ca* -> can canal car carry cart cat = 6\n" +
            "car* -> car carry cart = 3\n" +
            "th* -> that the = 5\n" +
            "x* -> = 0\n" +
            "True 4 False False 0\n");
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
