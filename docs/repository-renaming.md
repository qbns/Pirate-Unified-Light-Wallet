# Repository Renaming and Administration

This document outlines the procedure for renaming the Stashi-Wallet repository and updating local and remote git configurations.

## 1. GitHub Repository Renaming

1.  Navigate to `https://github.com/<owner>/Stashi-Wallet/settings` (or the current repository name).
2.  Under **General** -> **Repository name**, enter `Stashi-Wallet` and click **Rename**.
3.  GitHub automatically configures redirects for web URLs and git clone/fetch/push traffic from the old name to the new name.

## 2. Updating Local Git Remotes

Once the GitHub repository has been renamed on the server side:

```bash
# Update origin to the new repository URL
# (Replace <owner> with your GitHub username)
git remote set-url origin git@github.com:<owner>/Stashi-Wallet.git

# Ensure upstream is pointing to official Stashi-Wallet
git remote set-url upstream https://github.com/PirateNetwork/Stashi-Wallet.git

# Verify remotes
git remote -v
git fetch origin
git fetch upstream
```

## 3. Post-Renaming Checklist

-   **GitHub Pages**: If serving the user guide, verify the custom domain and Pages source branch settings in repository settings.
-   **Webhooks**: Update any external webhooks, Docker registry webhooks, or API tokens that referenced the old repository name.
-   **CI/CD**: Verify that GitHub Actions workflows continue to function correctly and that any hardcoded references in CI scripts (if any) are updated.
