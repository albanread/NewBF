// expect: 42
// N42: an editor's commands, done, undone and done again.
using System;
using System.Collections;

namespace UndoEditor;

interface ICommand
{
    void Do(String text);
    void Undo(String text);
    bool MergeWith(ICommand next) => false;
    void Describe(String to);
}

class InsertCommand : ICommand
{
    int mAt;
    append String mText;

    [AllowAppend]
    public this(int at, StringView text)
    {
        mAt = at;
        mText.Append(text);
    }

    public void Do(String text) => text.Insert(mAt, mText);
    public void Undo(String text) => text.Remove(mAt, mText.Length);

    public bool MergeWith(ICommand next)
    {
        let other = next as InsertCommand;
        if (other == null || other.mAt != mAt + mText.Length || other.mText == "\n")
            return false;
        mText.Append(other.mText);
        return true;
    }

    public void Describe(String to) => to.AppendF($"insert \"{mText}\" at {mAt}");
}

class DeleteCommand : ICommand
{
    int mAt, mCount;
    String mGone ~ delete _;

    public this(int at, int count)
    {
        mAt = at;
        mCount = count;
    }

    public void Do(String text)
    {
        delete mGone;
        mGone = new String(text, mAt, mCount);
        text.Remove(mAt, mCount);
    }

    public void Undo(String text) => text.Insert(mAt, mGone);
    public void Describe(String to) => to.AppendF($"delete {mCount} at {mAt}");
}

class Document
{
    public String mText = new .() ~ delete _;
    List<ICommand> mDone = new .() ~ DeleteContainerAndItems!(_);
    List<ICommand> mUndone = new .() ~ DeleteContainerAndItems!(_);
    public Event<delegate void(StringView what)> mChanged ~ _.Dispose();

    public int Depth => mDone.Count;

    public void Run(ICommand cmd)
    {
        cmd.Do(mText);
        ClearAndDeleteItems!(mUndone);
        if (mDone.IsEmpty || !mDone.Back.MergeWith(cmd))
            mDone.Add(cmd);
        else
            delete cmd;
        mChanged("do");
    }

    public bool Undo()
    {
        if (mDone.Count == 0)
            return false;
        let cmd = mDone.PopBack();
        cmd.Undo(mText);
        mUndone.Add(cmd);
        mChanged("undo");
        return true;
    }

    public bool Redo()
    {
        if (mUndone.IsEmpty)
            return false;
        ICommand cmd = mUndone.PopBack();
        defer mDone.Add(cmd);
        cmd.Do(mText);
        mChanged("redo");
        return true;
    }

    public void Type(StringView text)
    {
        for (int i < text.Length)
            Run(new InsertCommand(mText.Length, text.Substring(i, 1)));
    }

    public void History(String to)
    {
        for (let cmd in mDone)
        {
            if (@cmd.Index != 0)
                to.Append(", ");
            cmd.Describe(to);
        }
    }
}

class Program
{
    static int Main()
    {
        let doc = scope Document();
        int changes = 0;
        String last = scope .();
        doc.mChanged.Add(new [&] (what) =>
            {
                changes++;
                last.Set(what);
            });
        doc.Type("hello world");
        Seen.Line(scope $"'{doc.mText}' {doc.Depth} {changes}");
        doc.Run(new DeleteCommand(0, 6));
        doc.Run(new InsertCommand(0, "big "));
        doc.Type("!");
        Seen.Line(scope $"'{doc.mText}' {doc.Depth} {last}");
        Seen.Line(doc.History(.. scope .()));
        while (doc.Undo())
            Seen.Line(scope $"'{doc.mText}'");
        doc.Redo();
        doc.Redo();
        Seen.Line(scope $"'{doc.mText}' {last}");
        doc.Run(new InsertCommand(5, "ly"));
        Seen.Line(scope $"'{doc.mText}' {doc.Redo()} {changes}");
        return Seen.Done(
            "'hello world' 1 11\n" +
            "'big world!' 4 do\n" +
            "insert \"hello world\" at 0, delete 6 at 0, insert \"big \" at 0, insert \"!\" at 9\n" +
            "'big world'\n" +
            "'world'\n" +
            "'hello world'\n" +
            "''\n" +
            "'world' redo\n" +
            "'worldly' False 21\n");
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
