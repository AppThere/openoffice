#include <stdio.h>
#include <osl/mutex.hxx>

int main() {
    printf("Initializing sal...\n");
    osl::Mutex m;
    printf("Mutex created\n");
    m.acquire();
    printf("Mutex acquired\n");
    m.release();
    printf("Mutex released\n");
    return 0;
}
