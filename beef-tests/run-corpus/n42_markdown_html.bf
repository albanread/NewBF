// expect: 42
// N42: small Markdown made into HTML.
using System;
using System.Collections;

namespace Markdown;

enum Block
{
    case Heading(int level, StringView text);
    case Paragraph(String text);
    case Items(List<StringView> items, bool ordered);
    case Code(String text);

    public void Dispose()
    {
        switch (this)
        {
        case .Paragraph(let text): delete text;
        case .Items(let items, ?): delete items;
        case .Code(let text): delete text;
        default:
        }
    }
}

class Parser
{
    public List<Block> mBlocks = new .() ~ { for (var b in _) b.Dispose(); delete _; };

    static bool IsItem(StringView line, out StringView text, out bool ordered)
    {
        text = line;
        ordered = false;
        if (line.StartsWith("- "))
        {
            text.RemoveFromStart(2);
            return true;
        }
        let dot = line.IndexOf(". ");
        if (dot <= 0)
            return false;
        for (let c in line[..<dot].RawChars)
            if (!c.IsDigit)
                return false;
        text = line[(dot + 2)...];
        ordered = true;
        return true;
    }

    public void Parse(StringView source)
    {
        bool inCode = false;
        bool open = false;
        for (var line in source.Split('\n'))
        {
            if (line == "```")
            {
                inCode = !inCode;
                open = false;
                if (inCode)
                    mBlocks.Add(.Code(new .()));
                continue;
            }
            if (inCode)
            {
                if (mBlocks.Back case .Code(let text))
                    text.Append(line, "\n");
                continue;
            }
            line.Trim();
            if (line.IsEmpty)
            {
                open = false;
                continue;
            }
            int level = 0;
            while (level < line.Length && line[level] == '#')
                level++;
            if (level > 0 && level <= 6)
            {
                var text = line.Substring(level);
                text.TrimStart();
                mBlocks.Add(.Heading(level, text));
                open = false;
                continue;
            }
            if (IsItem(line, let text, let ordered))
            {
                List<StringView> items;
                if (open && mBlocks.Back case .Items(let found, ordered))
                    items = found;
                else
                    mBlocks.Add(.Items(items = new .(), ordered));
                items.Add(text);
                open = true;
                continue;
            }
            if (open && mBlocks.Back case .Paragraph(let last))
                last..Append(' ').Append(line);
            else
                mBlocks.Add(.Paragraph(new .(line)));
            open = true;
        }
    }
}

class Html
{
    public static void Inline(StringView text, String to)
    {
        bool bold = false, code = false;
        for (int i = 0; i < text.Length; i++)
        {
            switch (text[i])
            {
            case '*' when !code && i + 1 < text.Length && text[i + 1] == '*':
                to.Append(bold ? "</b>" : "<b>");
                bold ^= true;
                i++;
            case '`':
                to.Append(code ? "</code>" : "<code>");
                code = !code;
            case '<': to.Append("&lt;");
            case '>': to.Append("&gt;");
            case '&': to.Append("&amp;");
            case let c: to.Append(c);
            }
        }
    }

    public static void Write(List<Block> blocks, String to)
    {
        for (let block in blocks)
        {
            switch (block)
            {
            case .Heading(let level, let text):
                to.AppendF($"<h{level}>");
                Inline(text, to);
                to.AppendF($"</h{level}>\n");
            case .Paragraph(let text):
                to.Append("<p>");
                Inline(text, to);
                to.Append("</p>\n");
            case .Items(let items, let ordered):
                let tag = ordered ? "ol" : "ul";
                to.AppendF($"<{tag}>\n");
                for (let item in items)
                    to.AppendF($"  <li>{Inline(item, .. scope .())}</li>\n");
                to.AppendF($"</{tag}>\n");
            case .Code(let text):
                to.Append("<pre>", text, "</pre>\n");
            }
        }
    }
}

class Program
{
    static int Main()
    {
        let parser = scope Parser();
        parser.Parse("""
            # A **small** note

            Some text with `a < b` in it,
            over two lines & more.
            - one
            - two **bold** words
            1. first
            2. second

            ```
            if (x)
              return;
            ```
            ## End
            done
            """);
        Seen.Add(Html.Write(parser.mBlocks, .. scope .()));
        Seen.Line(scope $"{parser.mBlocks.Count} blocks");
        return Seen.Done(
            "<h1>A <b>small</b> note</h1>\n" +
            "<p>Some text with <code>a &lt; b</code> in it, over two lines &amp; more.</p>\n" +
            "<ul>\n" +
            "  <li>one</li>\n" +
            "  <li>two <b>bold</b> words</li>\n" +
            "</ul>\n" +
            "<ol>\n" +
            "  <li>first</li>\n" +
            "  <li>second</li>\n" +
            "</ol>\n" +
            "<pre>if (x)\n" +
            "  return;\n" +
            "</pre>\n" +
            "<h2>End</h2>\n" +
            "<p>done</p>\n" +
            "7 blocks\n");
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
