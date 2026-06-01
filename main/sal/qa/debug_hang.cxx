#include <windows.h>
#include <stdio.h>
#include <dbghelp.h>

#pragma comment(lib, "dbghelp.lib")

void PrintStack(HANDLE hProcess, HANDLE hThread) {
    STACKFRAME64 stackFrame = {0};
    CONTEXT context = {0};
    context.ContextFlags = CONTEXT_FULL;
    if (!GetThreadContext(hThread, &context)) {
        printf("GetThreadContext failed: %d\n", GetLastError());
        return;
    }

    DWORD machineType = IMAGE_FILE_MACHINE_AMD64;
    stackFrame.AddrPC.Offset = context.Rip;
    stackFrame.AddrPC.Mode = AddrModeFlat;
    stackFrame.AddrFrame.Offset = context.Rsp;
    stackFrame.AddrFrame.Mode = AddrModeFlat;
    stackFrame.AddrStack.Offset = context.Rsp;
    stackFrame.AddrStack.Mode = AddrModeFlat;

    if (!SymInitialize(hProcess, NULL, TRUE)) {
        printf("SymInitialize failed: %d\n", GetLastError());
    }

    printf("Call Stack:\n");
    int frame = 0;
    while (StackWalk64(machineType, hProcess, hThread, &stackFrame, &context, NULL, SymFunctionTableAccess64, SymGetModuleBase64, NULL)) {
        DWORD64 displacement = 0;
        char buffer[sizeof(SYMBOL_INFO) + MAX_SYM_NAME * sizeof(TCHAR)] = {0};
        PSYMBOL_INFO pSymbol = (PSYMBOL_INFO)buffer;
        pSymbol->SizeOfStruct = sizeof(SYMBOL_INFO);
        pSymbol->MaxNameLen = MAX_SYM_NAME;

        // Get module info
        IMAGEHLP_MODULE64 moduleInfo = {0};
        moduleInfo.SizeOfStruct = sizeof(IMAGEHLP_MODULE64);
        char moduleName[256] = "unknown";
        if (SymGetModuleInfo64(hProcess, stackFrame.AddrPC.Offset, &moduleInfo)) {
            // Extract file name from ImageName
            char* p = strrchr(moduleInfo.ImageName, '\\');
            if (!p) p = strrchr(moduleInfo.ImageName, '/');
            strcpy(moduleName, p ? p + 1 : moduleInfo.ImageName);
        }

        if (SymFromAddr(hProcess, stackFrame.AddrPC.Offset, &displacement, pSymbol)) {
            printf("  [%d] %s!%s + 0x%llx\n", frame++, moduleName, pSymbol->Name, displacement);
        } else {
            printf("  [%d] %s!Address: 0x%llx\n", frame++, moduleName, stackFrame.AddrPC.Offset);
        }
    }
}

int main(int argc, char** argv) {
    if (argc < 2) {
        printf("Usage: debug_hang <exe_path> [args]\n");
        return 1;
    }

    char cmdLine[4096] = {0};
    for (int i = 1; i < argc; ++i) {
        strcat(cmdLine, argv[i]);
        strcat(cmdLine, " ");
    }

    STARTUPINFO si = {0};
    si.cb = sizeof(si);
    PROCESS_INFORMATION pi = {0};

    if (!CreateProcess(NULL, cmdLine, NULL, NULL, FALSE, 0, NULL, NULL, &si, &pi)) {
        printf("CreateProcess failed: %d\n", GetLastError());
        return 1;
    }

    printf("Spawned process %d. Command line: %s\n", pi.dwProcessId, cmdLine);

    Sleep(2000);

    SuspendThread(pi.hThread);

    PrintStack(pi.hProcess, pi.hThread);

    ResumeThread(pi.hThread);

    TerminateProcess(pi.hProcess, 0);

    CloseHandle(pi.hProcess);
    CloseHandle(pi.hThread);
    return 0;
}
