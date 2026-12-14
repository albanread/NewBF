// NewBF corlib — what is seldom asked of System.Runtime.
extension Runtime
{
	public static void NotImplemented(String filePath = Compiler.CallerFilePath, int line = Compiler.CallerLineNum)
	{
		FatalError(scope $"Not implemented at line {line} in {filePath}");
	}
}
