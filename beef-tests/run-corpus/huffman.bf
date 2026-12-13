// expect: 42
// N41: Huffman coding: a heap on a list, bits in bytes, and back.
using System;
using System.Collections;

class Heap<T> where int : operator T <=> T
{
	List<T> mItems = new .() ~ delete _;
	public int Count => mItems.Count;
	public void Push(T v)
	{
		mItems.Add(v);
		int i = mItems.Count - 1;
		while (i > 0 && (mItems[i] <=> mItems[(i - 1) / 2]) < 0)
		{
			Swap!(mItems[i], mItems[(i - 1) / 2]);
			i = (i - 1) / 2;
		}
	}
	public T Pop()
	{
		T top = mItems[0];
		mItems[0] = mItems.Back;
		mItems.PopBack();
		int i = 0;
		while (true)
		{
			int least = i;
			for (int k in (2 * i + 1)...(2 * i + 2))
				if (k < mItems.Count && (mItems[k] <=> mItems[least]) < 0) least = k;
			if (least == i) return top;
			Swap!(mItems[i], mItems[least]);
			i = least;
		}
	}
}

class Tree
{
	public int mWeight;
	public int mOrder;
	public uint8 mByte;
	public Tree[2] mKids ~ { delete _[0]; delete _[1]; };
	public bool IsLeaf => mKids[0] == null;
}

struct Entry
{
	public Tree mTree;
	public static int operator<=>(Entry a, Entry b)
	{
		int c = a.mTree.mWeight <=> b.mTree.mWeight;
		return c != 0 ? c : a.mTree.mOrder <=> b.mTree.mOrder;
	}
}

class Coder
{
	Tree mRoot ~ delete _;
	(uint32 bits, int32 count)[256] mCodes;

	public this(Span<uint8> sample)
	{
		int[256] seen = .();
		for (let b in sample) seen[b]++;
		Heap<Entry> heap = scope .();
		int order = 0;
		for (int b < 256)
			if (seen[b] > 0) heap.Push(.() { mTree = new Tree() { mWeight = seen[b], mByte = (.)b, mOrder = order++ } });
		while (heap.Count > 1)
		{
			Tree a = heap.Pop().mTree, b = heap.Pop().mTree;
			heap.Push(.() { mTree = new Tree() { mWeight = a.mWeight + b.mWeight, mKids = .(a, b), mOrder = order++ } });
		}
		mRoot = heap.Pop().mTree;
		Walk(mRoot, 0, 0);
	}

	void Walk(Tree t, uint32 bits, int32 count)
	{
		if (t.IsLeaf) { mCodes[t.mByte] = (bits, count); return; }
		Walk(t.mKids[0], bits << 1, count + 1);
		Walk(t.mKids[1], bits << 1 | 1, count + 1);
	}

	public int Encode(Span<uint8> data, List<uint8> into)
	{
		int at = 0;
		for (let b in data)
		{
			let (bits, count) = mCodes[b];
			for (int32 i = count - 1; i >= 0; i--)
			{
				if (at % 8 == 0) into.Add(0);
				if ((bits >> i) & 1 != 0) into[at / 8] |= (uint8)(0x80 >> (at % 8));
				at++;
			}
		}
		return at;
	}

	public void Decode(Span<uint8> data, int bits, List<uint8> into)
	{
		Tree t = mRoot;
		for (int i < bits)
		{
			t = t.mKids[(data[i / 8] >> (7 - i % 8)) & 1];
			if (t.IsLeaf) { into.Add(t.mByte); t = mRoot; }
		}
	}
}

class Program
{
	public static int32 Main()
	{
		int bad = 0;
		String text = "she sells sea shells by the sea shore; the shells she sells are sea shells for sure";
		Span<uint8> raw = .((uint8*)text.Ptr, text.Length);
		Coder c = scope .(raw);
		List<uint8> packed = scope .(), back = scope .();
		int bits = c.Encode(raw, packed);
		c.Decode(packed, bits, back);
		if (back.Count != text.Length || StringView((char8*)back.Ptr, back.Count) != text) bad++;
		if (packed.Count >= text.Length / 2 + 4 || packed.Count != (bits + 7) / 8) { Console.WriteLine("{} {}", packed.Count, bits); bad++; }
		return bad == 0 ? 42 : (.)bad;
	}
}
