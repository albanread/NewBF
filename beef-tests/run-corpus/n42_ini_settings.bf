// expect: 42
// N42: settings in sections, read into the fields of objects.
using System;
using System.IO;
using System.Collections;

namespace IniSettings
{
    [AttributeUsage(.Field, .ReflectAttribute, ReflectUser = .All)]
    struct SettingAttribute : Attribute
    {
        public String mSection;
        public String mEnv;

        public this(String section, String env = null)
        {
            mSection = section;
            mEnv = env;
        }
    }

    class Ini
    {
        public append Dictionary<String, Dictionary<String, String>> mSections ~
            {
                for (let (name, values) in mSections)
                {
                    delete name;
                    DeleteDictionaryAndKeysAndValues!(values);
                }
            };
        public append List<(int line, String text)> mErrors ~ { for (let e in _) delete e.text; };

        Dictionary<String, String> Section(StringView name)
        {
            let key = scope String(name);
            if (mSections.TryGetValue(key, let found))
                return found;
            let made = new Dictionary<String, String>();
            mSections[new String(name)] = made;
            return made;
        }

        public void Parse(StringView text)
        {
            var section = Section("");
            for (var line in text.Split('\n'))
            {
                let number = @line.Pos;
                (void)number;
                let hash = line.IndexOf('#');
                if (hash >= 0)
                    line.RemoveToEnd(hash);
                line.Trim();
                if (line.IsEmpty)
                    continue;
                if (line[0] == '[')
                {
                    if (line[^1] != ']')
                    {
                        mErrors.Add((@line.MatchIndex + 1, new $"no end of section: {line}"));
                        continue;
                    }
                    section = Section(line[1...^2]);
                    continue;
                }
                let eq = line.IndexOf('=');
                if (eq == -1)
                {
                    mErrors.Add((@line.MatchIndex + 1, new $"no value: {line}"));
                    continue;
                }
                var key = line.Substring(0, eq);
                var value = line.Substring(eq + 1);
                key.Trim();
                value.Trim();
                Set(section, key, value);
            }
        }

        static void Set(Dictionary<String, String> section, StringView key, StringView value)
        {
            if (section.TryAddAlt(key, let keyPtr, let valuePtr))
            {
                *keyPtr = new String(key);
                *valuePtr = new String(value);
            }
            else
                (*valuePtr).Set(value);
        }

        public bool Get(StringView section, StringView key, String to)
        {
            if (!mSections.TryGetValueAlt(section, let values))
                return false;
            if (!values.TryGetValueAlt(key, let value))
                return false;
            to.Append(value);
            return true;
        }
    }

    [Reflect(.All)]
    class Settings
    {
        [Setting("window")]
        public int32 width = 640;
        [Setting("window")]
        public int32 height = 480;
        [Setting("window", "NBF_FULLSCREEN")]
        public bool fullscreen;
        [Setting("net")]
        public float timeout = 1.5f;

        public void Load(Ini ini)
        {
            for (let field in typeof(Self).GetFields())
            {
                if (!(field.GetCustomAttribute<SettingAttribute>() case .Ok(let attr)))
                    continue;
                let text = scope String();
                if (attr.mEnv == null || Environment.GetEnvironmentVariable(attr.mEnv, text) case .Err)
                    if (!ini.Get(attr.mSection, field.Name, text))
                        continue;
                switch (field.FieldType)
                {
                case typeof(int32):
                    if (int32.Parse(text) case .Ok(let v))
                        field.SetValue(this, v);
                case typeof(bool):
                    field.SetValue(this, text == "true" || text == "1");
                case typeof(float):
                    if (float.Parse(text) case .Ok(let v))
                        field.SetValue(this, v);
                default:
                    Runtime.FatalError();
                }
            }
        }
    }

    class Program
    {
        static int Main()
        {
            let path = scope String();
            Path.GetTempPath(path);
            path.AppendF($"nbf_ini_{Environment.GetProcessId()}.ini");
            defer File.Delete(path).IgnoreError();
            File.WriteAllText(path, """
                # settings
                [window]
                width = 800   # wide
                fullscreen = false
                width = 1024
                [broken
                oops
                [net]
                timeout = 0.25
                """).IgnoreError();

            let text = scope String();
            if (File.ReadAllText(path, text) case .Err)
                return 1;
            let ini = scope Ini();
            ini.Parse(text);
            for (let (line, what) in ini.mErrors)
                Seen.Line(scope $"{line}: {what}");

            let s = scope Settings();
            s.Load(ini);
            Seen.Line(scope $"{s.width}x{s.height} {s.fullscreen} {s.timeout}");
            Environment.SetEnvironmentVariable("NBF_FULLSCREEN", "1");
            s.Load(ini);
            Seen.Line(scope $"{s.width}x{s.height} {s.fullscreen} {s.timeout}");
            return Seen.Done(
            "6: no end of section: [broken\n" +
            "7: no value: oops\n" +
            "1024x480 False 0.25\n" +
            "1024x480 True 0.25\n");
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
