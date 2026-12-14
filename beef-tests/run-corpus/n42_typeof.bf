// expect: 42
// N42: typeof of pointers, arrays, tuples and function types, and what a Type
// says of itself.
using System; using System.Collections;
enum Col { Red, Green }
class K {}
class Holder<T> { public T mV; public Type Tell() => typeof(T); public bool IsIt() => typeof(T) == typeof(int*); }
class Program
{
    static void P<T>(T t) { Seen.Add(scope $"{t} "); }
    static void In<T>() { P(typeof(T)); P(typeof(T*)); P(typeof(T[])); P(typeof(T) == typeof(int)); P(typeof((T, T[]))); Seen.Line(); }
    static void What(Type t) { Seen.Line(scope $"{t} {t.Size} {t.IsPointer} {t.IsArray} {t.IsSizedArray} {t.IsObject} {t.IsValueType} {t.IsPrimitive} {t.IsStruct} {t.IsTuple} {t.IsEnum}"); }
    public static int Main()
    {
        What(typeof(int*)); What(typeof(int[])); What(typeof(int[3])); What(typeof((int, Col))); What(typeof(K)); What(typeof(Col)); What(typeof(int8)); What(typeof(void*)); What(typeof(K[,])); What(typeof(int[2][3]));
        P(typeof(int*) == typeof(int*)); P(typeof(int*) == typeof(int32*)); P(typeof(int[]) == typeof(int*)); P(typeof(Col*) != typeof(int8*)); P(typeof(List<int>[]) == typeof(List<int>[])); P(typeof((int a, Col b)));
        Seen.Line();
        P(typeof(function int(K, int*))); P(typeof(delegate void(String))); P(typeof(char8**)); P(typeof(int*[3]));
        Seen.Line();
        In<int>(); In<Col>(); In<K>(); In<char8>(); In<K[]>();
        P(scope Holder<int*>().Tell()); P(scope Holder<int*>().IsIt()); P(scope Holder<int>().IsIt());
        Seen.Line();
        Type t = typeof(int*); P(t == typeof(int*)); P(typeof(int*).IsPointer); P(typeof(K).IsPointer);
        Seen.Line();
        return Seen.Done(
            "int* 8 True False False False False False False False False\n" +
            "int[] 8 False True False True False False False False False\n" +
            "int[3] 24 False False True False False False False False False\n" +
            "(int, Col) 9 False False False False True False True True False\n" +
            "K 8 False False False True False False False False False\n" +
            "Col 1 False False False False True False False False True\n" +
            "int8 1 False False False False True True False False False\n" +
            "void* 8 True False False False False False False False False\n" +
            "K[,] 8 False True False True False False False False False\n" +
            "int[2][3] 48 False False True False False False False False False\n" +
            "True True True False True (int a, Col b) \n" +
            "function int(K, int*) delegate void(System.String) char8** int*[3] \n" +
            "int int* int[] True (int, int[]) \n" +
            "Col Col* Col[] False (Col, Col[]) \n" +
            "K K* K[] False (K, K[]) \n" +
            "char8 char8* char8[] False (char8, char8[]) \n" +
            "K[] K[]* K[][] False (K[], K[][]) \n" +
            "int* True False \n" +
            "True True False \n");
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
