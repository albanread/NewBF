// expect: 42
// N42: records of a fixed size in a file, read and changed in place.
using System;
using System.IO;
using System.Collections;

namespace RecordStore
{
    /// Fixed records in a file, found through an index kept at its end.
    class Store
    {
        [CRepr]
        struct Header
        {
            public uint32 mMagic;
            public int32 mCount;
            public int64 mIndexAt;
        }

        [CRepr]
        struct Record
        {
            public char8[16] mName;
            public int32 mAmount;
            public double mPrice;

            public StringView Name
            {
                get mut => .(&mName);
                set mut
                {
                    mName = default;
                    value.CopyTo(Span<char8>(&mName, Math.Min(value.Length, 15)));
                }
            }
        }

        const uint32 cMagic = 0x52533031;
        FileStream mFile = new .() ~ delete _;
        Header mHeader;
        Dictionary<String, int32> mIndex = new .() ~ DeleteDictionaryAndKeys!(_);

        public int Count => mHeader.mCount;

        public enum Error
        {
            case NotFound;
            case BadFile(StringView why);
            case IO;
        }

        public Result<void, Error> Create(StringView path)
        {
            if (mFile.Open(path, .Create, .ReadWrite) case .Err)
                return .Err(.IO);
            mHeader = .() { mMagic = cMagic, mIndexAt = sizeof(Header) };
            mFile.Write(mHeader);
            return .Ok;
        }

        public Result<void, Error> Open(StringView path)
        {
            if (mFile.Open(path, .Open, .ReadWrite) case .Err(let err))
                return .Err((err == .NotFound) ? .NotFound : .IO);
            if (!(mFile.Read<Header>() case .Ok(out mHeader)))
                return .Err(.BadFile("short"));
            if (mHeader.mMagic != cMagic)
                return .Err(.BadFile("magic"));
            mFile.Position = mHeader.mIndexAt;
            for (int32 i < mHeader.mCount)
            {
                uint8 length = mFile.Read<uint8>();
                char8[255] text = ?;
                if (mFile.TryRead(.((uint8*)&text, length)) case .Err)
                    return .Err(.IO);
                mIndex[new String(&text, length)] = i;
            }
            return .Ok;
        }

        static int64 At(int32 i) => sizeof(Header) + (int64)i * strideof(Record);

        public void Put(StringView name, int32 amount, double price)
        {
            Record r = .() { mAmount = amount, mPrice = price };
            r.Name = name;
            int32 at;
            if (!mIndex.TryGetValue(scope String(name), out at))
            {
                at = mHeader.mCount++;
                mIndex.Add(new String(name), at);
                mHeader.mIndexAt = At(mHeader.mCount);
            }
            mFile.Position = At(at);
            mFile.Write(r);
        }

        public Result<(int32 amount, double price), Error> Get(StringView name)
        {
            if (!mIndex.TryGetValueAlt(name, let at))
                return .Err(.NotFound);
            mFile.Seek(At(at));
            if (!(mFile.Read<Record>() case .Ok(var r)))
                return .Err(.IO);
            if (r.Name != name)
                return .Err(.BadFile("index"));
            return .Ok((r.mAmount, r.mPrice));
        }

        public void Close()
        {
            mFile.Position = mHeader.mIndexAt;
            String[] names = scope .[mHeader.mCount];
            for (let (name, i) in mIndex)
                names[i] = name;
            for (let name in names)
            {
                mFile.Write((uint8)name.Length);
                mFile.TryWrite(.((.)name.Ptr, name.Length)).IgnoreError();
            }
            mFile.SetLength(mFile.Position).IgnoreError();
            mFile.Position = 0;
            mFile.Write(mHeader);
            mFile.Close();
        }
    }

    class Program
    {
        static int Main()
        {
            let path = scope String();
            Path.GetTempPath(path);
            path.AppendF($"nbf_store_{Environment.GetProcessId()}.dat");
            defer File.Delete(path).IgnoreError();
            {
                let store = scope Store();
                if (store.Open(path) case .Err(.NotFound))
                    Seen.Line("making it");
                store.Create(path).IgnoreError();
                store.Put("nails", 1200, 0.02);
                store.Put("hammers", 7, 12.5);
                store.Put("saws", 3, 20);
                store.Put("nails", 900, 0.025);
                store.Close();
            }
            {
                let store = scope Store();
                if (store.Open(path) case .Err(let e))
                {
                    Seen.Line(scope $"{e}");
                    return 1;
                }
                Seen.Line(scope $"{store.Count} records");
                for (let name in StringView[?]("saws", "nails", "glue"))
                {
                    switch (store.Get(name))
                    {
                    case .Ok((let amount, let price)): Seen.Line(scope $"{name}: {amount} at {price}");
                    case .Err(.NotFound): Seen.Line(scope $"{name}: none");
                    case .Err(let e): Seen.Line(scope $"{name}: {e}");
                    }
                }
            }
            File.WriteAllText(path, "this is no store, only a text").IgnoreError();
            if (scope Store().Open(path) case .Err(.BadFile(let why)))
                Seen.Line(scope $"bad: {why}");
            return Seen.Done(
            "making it\n" +
            "3 records\n" +
            "saws: 3 at 20\n" +
            "nails: 900 at 0.025\n" +
            "glue: none\n" +
            "bad: magic\n");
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
