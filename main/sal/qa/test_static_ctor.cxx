#include <stdio.h>

struct StaticObj {
    StaticObj() {
        printf("StaticObj constructor!\n");
    }
};

StaticObj g_static_obj;

int main() {
    printf("Inside main!\n");
    return 0;
}
