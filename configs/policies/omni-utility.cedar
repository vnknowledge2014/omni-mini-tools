// Omni Utility GAP Cedar authorization policies.
// Default posture: deny unless explicitly permitted; forbid always overrides permit.

// 1. Read-only discovery and traversal across T0 compute shards and non-net T1 metadata.
@id("permit-omni-utility-readonly")
permit (
    principal,
    action in [Action::"Discover", Action::"Traverse"],
    resource
) when {
    principal.tenant == resource.tenant
        && (principal.scopes.contains("read") || principal.scopes.contains("read:all"))
        && (resource.trust == "T0" || (resource.trust == "T1" && resource.branch != "omni_utility_net"))
};

// 2. Execute pure T0 read/query operations (deterministic Omni Utility tools + GAP built-in query ops).
@id("permit-omni-utility-t0-execute")
permit (
    principal,
    action == Action::"Execute",
    resource
) when {
    principal.tenant == resource.tenant
        && (principal.scopes.contains("read") || principal.scopes.contains("read:all"))
        && resource.trust == "T0"
        && resource.sideEffect == "NONE"
};

// 3. Mutate / submit tasks on T0 non-deterministic generators and GAP tasks.
//    Permits explicit `mutate:run` callers, verified local Unix IPC callers, or
//    dev-mode anonymous callers (when auth.allow_anonymous = true).
@id("permit-omni-utility-t0-mutate")
permit (
    principal,
    action in [Action::"Mutate", Action::"Execute", Action::"SubmitTask", Action::"CancelTask"],
    resource
) when {
    principal.tenant == resource.tenant
        && resource.trust == "T0"
        && (resource.sideEffect == "NONE" || resource.sideEffect == "REVERSIBLE" || resource.branch == "gap")
        && (
            principal.scopes.contains("mutate:run")
                || (principal has transport_origin && principal.transport_origin == "local_unix_socket")
                || (principal.id == "anonymous" && principal.scopes.contains("read"))
        )
};

// 4. External HTTP network branch (`omni_utility_net`, T1, IRREVERSIBLE):
//    - Discovering/submitting the branch requires explicit `omni-utility:net` (`INV-05`).
//    - Executing/mutating requires BOTH explicit `omni-utility:net` scope AND four-eyes approval context.
@id("permit-omni-utility-net-discover")
permit (
    principal,
    action in [Action::"Discover", Action::"Traverse", Action::"SubmitTask", Action::"CancelTask"],
    resource
) when {
    principal.tenant == resource.tenant
        && principal.scopes.contains("omni-utility:net")
        && resource.trust == "T1"
        && resource.branch == "omni_utility_net"
};

@id("permit-omni-utility-net-approved")
permit (
    principal,
    action in [Action::"Execute", Action::"Mutate"],
    resource
) when {
    principal.tenant == resource.tenant
        && principal.scopes.contains("omni-utility:net")
        && resource.trust == "T1"
        && resource.branch == "omni_utility_net"
        && context.approved
        && context.approverIsDifferent
};

// 4b. M19 Semantic-First Computer Use (`browser`, `computer`, TrustTier T2):
//     GAP coerces all T2 operation side-effects to UNKNOWN at snapshot composition (`SEC-021`),
//     so `cua:read` permits read-only actions (`Discover`, `Traverse`, `Execute` — NEVER `Mutate`)
//     on T2 (`NONE` or `UNKNOWN`) plus synthesized non-`omni_utility_net` T1 return-type fields (`NONE`).
//     `cua:act` allows T2 mutations ONLY with four-eyes approval (`context.approved && context.approverIsDifferent`).
@id("permit-omni-utility-cua-t2-read")
permit (
    principal,
    action in [Action::"Discover", Action::"Traverse", Action::"Execute"],
    resource
) when {
    principal.tenant == resource.tenant
        && principal.scopes.contains("cua:read")
        && (
            (resource.trust == "T2" && (resource.sideEffect == "NONE" || resource.sideEffect == "UNKNOWN"))
                || (resource.trust == "T1" && resource.branch != "omni_utility_net" && resource.sideEffect == "NONE")
        )
};

@id("permit-omni-utility-cua-t2-act-approved")
permit (
    principal,
    action == Action::"Mutate",
    resource
) when {
    principal.tenant == resource.tenant
        && resource.trust == "T2"
        && principal.scopes.contains("cua:act")
        && context.approved
        && context.approverIsDifferent
};

// 4c. Declarative Local/IPC/SSH & Federated Peer Subgraphs (`protocol = "peer"`, TrustTier T2,
//     FED-020..FED-022): read-only discovery/execution requires explicit `peer:read` scope;
//     mutations on T2 peers remain blocked by `forbid-mutate-untrusted-t2-unapproved`.
@id("permit-omni-utility-peer-t2-read")
permit (
    principal,
    action in [Action::"Discover", Action::"Traverse", Action::"Execute"],
    resource
) when {
    principal.tenant == resource.tenant
        && principal.scopes.contains("peer:read")
        && (
            (resource.trust == "T2" && (resource.sideEffect == "NONE" || resource.sideEffect == "UNKNOWN"))
                || (resource.trust == "T1" && resource.branch != "omni_utility_net" && resource.sideEffect == "NONE")
        )
};

// 4d. GAP v2.1 / v2.2 M22/M23 Enterprise A2A fleet introspection (`PROF-005`..`PROF-006`)
//     and opt-in T1 workspace read (`docs`, `lsp`, `media`, `code`).
@id("permit-omni-utility-fleet-introspect")
permit (
    principal,
    action == Action::"AdminSchema",
    resource is Element
) when {
    principal.tenant == resource.tenant
        && principal.scopes.contains("fleet:inspect")
        && resource.id == "inspect_fleet_runtime"
        && resource.classification == "fleet_runtime"
        && resource.trust != "T2"
};

@id("permit-omni-utility-t1-workspace-read")
permit (
    principal,
    action == Action::"Execute",
    resource
) when {
    principal.tenant == resource.tenant
        && principal.scopes.contains("workspace:read")
        && resource.trust == "T1"
        && resource.branch != "omni_utility_net"
        && resource.sideEffect == "NONE"
};

// 5. Approval decisions (four-eyes enforced via forbid-self-approval) and schema/admin scopes.
@id("permit-omni-utility-decide-approval")
permit (
    principal,
    action == Action::"DecideApproval",
    resource is Approval
) when {
    principal.tenant == resource.tenant
        && (principal.scopes.contains("approve:decide") || principal.scopes.contains("admin:policy"))
};

@id("permit-omni-utility-schema-admin")
permit (
    principal,
    action in [Action::"Discover", Action::"Execute", Action::"AdminSchema"],
    resource
) when {
    principal.tenant == resource.tenant
        && principal.scopes.contains("admin:schema")
};

@id("permit-omni-utility-policy-admin")
permit (
    principal,
    action,
    resource
) when {
    principal.scopes.contains("admin:policy")
        && (principal.tenant == resource.tenant || principal.scopes.contains("admin:impersonate"))
};

// --- Explicit safety guardrails (forbid overrides all permits) ---

@id("forbid-cross-tenant-without-impersonate")
forbid (
    principal,
    action,
    resource
) when {
    principal.tenant != resource.tenant
        && !(principal.scopes.contains("admin:impersonate"))
};

@id("forbid-self-approval")
forbid (
    principal,
    action == Action::"DecideApproval",
    resource is Approval
) when {
    principal.id == resource.requester
};

@id("forbid-mutate-untrusted-t2-unapproved")
forbid (
    principal,
    action == Action::"Mutate",
    resource
) when {
    resource.trust == "T2"
        && !(principal.scopes.contains("cua:act") && context.approved && context.approverIsDifferent)
};

@id("forbid-omni-utility-net-missing-scope")
forbid (
    principal,
    action in [Action::"Execute", Action::"Mutate", Action::"SubmitTask"],
    resource
) when {
    resource.branch == "omni_utility_net"
        && !(principal.scopes.contains("omni-utility:net"))
};

@id("forbid-omni-utility-net-discover-missing-scope")
forbid (
    principal,
    action in [Action::"Discover", Action::"Traverse"],
    resource
) when {
    resource.branch == "omni_utility_net"
        && !(principal.scopes.contains("omni-utility:net") || principal.scopes.contains("admin:schema") || principal.scopes.contains("admin:policy"))
};

@id("forbid-mutate-irreversible-or-unknown-unapproved")
forbid (
    principal,
    action == Action::"Mutate",
    resource
) when {
    (resource.sideEffect == "IRREVERSIBLE" || resource.sideEffect == "UNKNOWN")
        && !(context.approved && context.approverIsDifferent)
        && !context.isCompensation
};

@id("forbid-mutate-rule-of-two-high-risk")
forbid (
    principal,
    action == Action::"Mutate",
    resource
) when {
    context.riskScore >= 100
        && !(context.approved && context.approverIsDifferent)
};

@id("forbid-mutate-tainted-dataflow")
forbid (
    principal,
    action == Action::"Mutate",
    resource
) when {
    context.taintedDataflow
        && !(context.approved && context.approverIsDifferent)
};

@id("forbid-quarantined-or-disabled-resource")
forbid (
    principal,
    action in [Action::"Discover", Action::"Execute", Action::"Traverse", Action::"Mutate", Action::"SubmitTask"],
    resource
) when {
    resource has status && (resource.status == "QUARANTINED" || resource.status == "DISABLED")
};
