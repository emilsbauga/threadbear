#include "contacts-sandbox.h"
#include <sandbox.h>
#include <stdio.h>

// AppKit can ask Contacts services while initializing native controls. Keep
// that traffic and Contacts stores outside native tests, including children.
// This is a Contacts boundary, not a sandbox for every kind of personal data.
static const char *profile =
    "(version 1)(allow default)"
    "(deny file-read* file-write*"
    " (regex #\"/Library/Application Support/AddressBook(/|$)\")"
    " (regex #\"/Library/Containers/com[.]apple[.](AddressBook|Contacts|addressbook)([.]|/|$)\")"
    " (regex #\"/Library/Group Containers/[^/]*(contacts|Contacts|AddressBook|addressbook)(/|$)\"))"
    "(deny mach-lookup"
    " (global-name-regex #\"^com[.]apple[.](contactsd|contacts|AddressBook|addressbook)([.]|$)\"))";

static int installed;

int TBInstallContactsTestSandbox(void) {
    if (installed) return 0;
    char *error = NULL;
    // macOS still provides this process-local API, used by sandbox-exec.
    // Its deprecation does not offer another API for a test-only sandbox.
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-declarations"
    int result = sandbox_init(profile, 0, &error);
    if (result != 0) fprintf(stderr, "Contacts test sandbox could not install: %s\n", error ? error : "unknown error");
    if (error) sandbox_free_error(error);
#pragma clang diagnostic pop
    if (result == 0) installed = 1;
    return result;
}

int TBContactsTestSandboxInstalled(void) {
    return installed;
}
