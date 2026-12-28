# Security Policy

## Supported Versions

Security updates are applied to the `main` branch. Once tagged releases are published, only the latest release tag and `main` are supported.

## Reporting a Vulnerability

### Private Vulnerability Reporting

We use GitHub's private vulnerability reporting feature to securely report security vulnerabilities.

**To report a security vulnerability:**

1. Visit the [Security Advisories](https://github.com/leojay-net/Stellar-Dex-Chat/security/advisories) page
2. Click "Report a vulnerability"
3. Fill in the details of the vulnerability
4. Submit the report privately

This ensures that the report is only visible to the repository maintainers until a fix is released.

### What to Include

Please include as much of the following information as possible:

- A description of the vulnerability
- Steps to reproduce the vulnerability
- Proof of concept (if applicable)
- Potential impact of the vulnerability
- Any suggested mitigations or fixes

### Scope

#### In Scope
- Smart contracts: `Dechat/stellar-contracts/`
- Frontend application: `Dechat/dex_with_fiat_frontend/`
- Next.js API routes: `Dechat/dex_with_fiat_frontend/src/app/api/` (including the Paystack webhook at `Dechat/dex_with_fiat_frontend/src/app/api/webhook/route.ts`)
- CI/CD and deployment workflows: `.github/workflows/`

#### Out of Scope
- Testnet funds or test-only configurations
- Third-party service vulnerabilities in Paystack or Gemini
- Known advisories already tracked by Dependabot or `.github/workflows/security-audit.yml`

### Severity & Response Targets

- **Initial response**: Within 48 hours of receiving a report
- **Triaging**: Within 7 days of receiving a report

| Severity | Examples | Target Fix Timeline |
| --- | --- | --- |
| **Critical** | Funds at risk, unauthorized contract drain, admin/auth bypass | 24–72 hours |
| **High** | Webhook signature bypass, sensitive data exposure, privilege escalation | 7 days |
| **Medium** | Denial of service, partial data leak, non-critical logic flaw | 14 days |
| **Low** | Minor information disclosure, hardening improvements | 30 days |

### Disclosure Process

1. Once a fix is verified, maintainers publish a GitHub Security Advisory (and request a CVE when applicable).
2. Fixes are committed using the `security:` commit type so they appear in the `Security` section of `CHANGELOG.md` (configured in `cliff.toml`).
3. Reporters are credited in the advisory and changelog unless they prefer to remain anonymous.

### Security Best Practices

- Never include private keys or sensitive data in code
- Use environment variables for configuration
- Keep dependencies up to date
- Follow the principle of least privilege
- Audit smart contracts before deployment

### Acknowledgments

We appreciate responsible disclosure and will acknowledge security researchers who help improve the security of this project (with their permission).

## Threat Model & Dependency Audits

- Threat model and residual risks for the FiatBridge contract: [Dechat/stellar-contracts/docs/THREAT_MODEL.md](Dechat/stellar-contracts/docs/THREAT_MODEL.md).
- Automated dependency and security audits: [.github/workflows/security-audit.yml](.github/workflows/security-audit.yml).
